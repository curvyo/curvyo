//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slices 10b (Smoothieware) and 10c (Duet,
//! `config.g`) for `curvyo-connector-io`, written from the criteria and ADR xc9v before the
//! implementation's tests were read. Three layers:
//!
//! * the Smoothieware dialogue driven at the `Controller` level against a recording board with a
//!   state (so a test can inject a time, a lost link, a lying read-back) (S10b-C2, C3, C7);
//! * the Duet `config.g` file protocol with real temporary files and a file system that fails or
//!   lies (S10c-C3, C4, C8);
//! * the connector over the wire with a TCP double per firmware: owner and member, locks from the
//!   applied config, `admin.log`, `file_base`, every motion message, Stop (S10b-C4, S10c-C5), and
//!   the config format 9 (S10b-C7, S10c-C8).
//!
//! A byte recording of a double ignores the status polls (here: there are none for these kinds).
#![cfg(target_os = "linux")]
#![allow(
    clippy::assert_is_empty,
    clippy::case_sensitive_file_extension_comparisons,
    clippy::format_push_string,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::needless_pass_by_value,
    clippy::type_complexity,
    clippy::manual_contains,
    clippy::redundant_closure_for_method_calls,
    clippy::cast_possible_truncation,
    dead_code
)]

mod common;

use std::collections::BTreeSet;
use std::io;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{WAIT, service as svc_mod};
use curvyo_connector_core::ini::FileHash;
use curvyo_connector_core::virtual_duet::VirtualDuet;
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ControllerCommand, ControllerConfig, ErrorCode, Event, Message,
    Role, SettingKey, SettingWrite, SettingsSource, WriteOutcome, WriteValue,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect_as, open_paired_as};
use curvyo_connector_io::config_file;
use curvyo_connector_io::controller::Controller;
use curvyo_connector_io::duet::DuetController;
use curvyo_connector_io::file_settings::FileSettings;
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::settings_file::{FileError, FileSystem, IniStore, RealFs, hash_of};
use curvyo_connector_io::smoothie::SmoothieController;
use curvyo_connector_io::token::Token;

const SM_CONFIG: &str = "# Smoothie config\r\nalpha_steps_per_mm 80   # X steps\r\nbeta_steps_per_mm  80\t# Y steps\r\ngamma_steps_per_mm 1600\r\nalpha_step_pin 2.0^\r\ndefault_feed_rate 4000\r\nacceleration 3000 # mm/s2\r\nuart0.baud_rate 115200\r\n";

const DU_CONFIG: &str = "; Duet config\r\nG21\r\nM550 P\"a;b\"  ; name\r\nM92 X80 Y80 Z400 E420:420  ; steps\r\nM203 X6000 Y6000 Z180\r\nM201 X500 Y500 Z20\r\nM208 X0 Y0 Z0 S1\r\nM208 X300 Y200\r\nM98 P\"override.g\"\r\n";

fn sk(name: &str) -> SettingKey {
    SettingKey::of_smoothie(name)
}

fn dk(code: &str, letter: char) -> SettingKey {
    SettingKey::of_duet(code, letter)
}

fn row(key: SettingKey, value: &str) -> SettingWrite {
    SettingWrite {
        key,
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

fn stamp() -> Box<dyn Fn() -> String + Send> {
    Box::new(|| "20261215T101530Z".to_owned())
}

// ---------------------------------------------------------------------------------------------
// A Smoothieware board with a state, as a line-oriented double: `cat`, `config-set sd`,
// `config-get sd`, `M112`; anything else is recorded as an intruder.
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct BoardState {
    config: Vec<u8>,
    /// Every complete line received, trimmed.
    received: Vec<String>,
    pending: Vec<u8>,
    /// `config-set` of this key answers `error`.
    error_on: Option<String>,
    /// `config-get` of this key answers a value that was not set.
    lie_on: Option<String>,
    /// No answer at all.
    silent: bool,
    /// The backups folder, read when the first `config-set` arrives.
    backups: Option<PathBuf>,
    backup_at_first_set: Option<Vec<Vec<u8>>>,
}

fn is_blank(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

/// The byte range of the value of `key` in `config`, a plain scan on lines.
fn value_range(config: &[u8], key: &str) -> Option<std::ops::Range<usize>> {
    let mut at = 0;
    for line in config.split_inclusive(|b| *b == b'\n') {
        let body = line
            .iter()
            .position(|b| !is_blank(*b))
            .unwrap_or(line.len());
        if line[body..].starts_with(key.as_bytes())
            && line.get(body + key.len()).is_some_and(|b| is_blank(*b))
        {
            let mut from = body + key.len();
            while line.get(from).is_some_and(|b| is_blank(*b)) {
                from += 1;
            }
            let mut to = from;
            while line
                .get(to)
                .is_some_and(|b| !is_blank(*b) && *b != b'#' && *b != b'\r' && *b != b'\n')
            {
                to += 1;
            }
            return Some(at + from..at + to);
        }
        at += line.len();
    }
    None
}

impl BoardState {
    fn new(config: &str) -> Self {
        Self {
            config: config.as_bytes().to_vec(),
            ..Self::default()
        }
    }

    fn lines(&self) -> Vec<String> {
        self.received.clone()
    }

    fn sets(&self) -> Vec<String> {
        self.received
            .iter()
            .filter(|l| l.starts_with("config-set"))
            .cloned()
            .collect()
    }

    /// Takes bytes written to the board; the bytes it answers.
    fn take(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(at) = self.pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=at).collect();
            let line = String::from_utf8_lossy(&line).trim().to_owned();
            self.received.push(line.clone());
            if self.silent {
                continue;
            }
            out.extend(self.answer(&line));
        }
        out
    }

    fn answer(&mut self, line: &str) -> Vec<u8> {
        let words: Vec<&str> = line.split(' ').collect();
        match words.as_slice() {
            ["cat", _] => {
                let mut out = self.config.clone();
                out.extend_from_slice(b"ok\r\n");
                out
            }
            ["config-set", "sd", key, value] => {
                if self.backup_at_first_set.is_none()
                    && let Some(dir) = &self.backups
                {
                    self.backup_at_first_set = Some(
                        listing(dir)
                            .iter()
                            .map(|n| std::fs::read(dir.join(n)).unwrap())
                            .collect(),
                    );
                }
                if self.error_on.as_deref() == Some(key) {
                    return b"error: could not set the value\r\nok\r\n".to_vec();
                }
                if let Some(range) = value_range(&self.config, key) {
                    self.config.splice(range, value.bytes());
                }
                b"ok\r\n".to_vec()
            }
            ["config-get", "sd", key] => {
                let value = if self.lie_on.as_deref() == Some(key) {
                    "999".to_owned()
                } else {
                    value_range(&self.config, key)
                        .map(|r| String::from_utf8_lossy(&self.config[r]).into_owned())
                        .unwrap_or_default()
                };
                format!("{key} is set to {value}\r\nok\r\n").into_bytes()
            }
            _ => b"ok\r\n".to_vec(),
        }
    }
}

/// Every line a Smoothie board may ever get from Curvyo: `cat`, one `config-set` with a plain
/// decimal number, `config-get`, and (Stop) `M112`. Nothing else: no reset, no G-code.
fn allowed_smoothie_line(line: &str) -> bool {
    let number = |v: &str| {
        let body = v.strip_prefix('-').unwrap_or(v);
        let (i, f) = body
            .split_once('.')
            .map_or((body, None), |(i, f)| (i, Some(f)));
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        digits(i) && f.is_none_or(digits)
    };
    let key = |k: &str| {
        !k.is_empty()
            && k.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
    };
    let w: Vec<&str> = line.split(' ').collect();
    match w.as_slice() {
        ["cat", path] => path.starts_with('/') && !path.contains(".."),
        ["config-set", "sd", k, v] => key(k) && number(v),
        ["config-get", "sd", k] => key(k),
        ["M112"] => true,
        _ => false,
    }
}

struct Sm {
    ctl: SmoothieController,
    board: BoardState,
    at: Duration,
    backups: PathBuf,
    _dir: tempfile::TempDir,
}

fn sm_with(config: &str, fs: Option<Box<dyn FileSystem>>) -> Sm {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups").join("mill");
    let mut ctl = SmoothieController::new(
        "smoothie-test",
        "/sd/config",
        fs.unwrap_or_else(|| Box::new(RealFs)),
        backups.clone(),
        stamp(),
    );
    ctl.link(true);
    let mut board = BoardState::new(config);
    board.backups = Some(backups.clone());
    Sm {
        ctl,
        board,
        at: Duration::from_secs(1),
        backups,
        _dir: dir,
    }
}

fn sm() -> Sm {
    sm_with(SM_CONFIG, None)
}

impl Sm {
    /// Runs the dialogue until nothing is written and nothing arrives.
    fn pump(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        let mut feed: Vec<u8> = Vec::new();
        for _ in 0..500 {
            let adv = self.ctl.advance(&feed, self.at);
            feed.clear();
            events.extend(adv.events);
            if adv.write.is_empty() {
                break;
            }
            feed = self.board.take(&adv.write);
            if feed.is_empty() {
                break;
            }
        }
        events
    }

    fn read(&mut self) -> (FileHash, Vec<Event>) {
        let mut events = self
            .ctl
            .command(&ControllerCommand::ReadSettings, None, self.at);
        events.extend(self.pump());
        let hash = events
            .iter()
            .find_map(|e| match e {
                Event::FileSettingsRead { file: Some(f), .. } => Some(f.hash.clone()),
                _ => None,
            })
            .expect("a read with a file");
        (hash, events)
    }

    fn write(&mut self, rows: Vec<SettingWrite>, base: Option<FileHash>) -> Vec<Event> {
        let mut events = self.ctl.command(
            &ControllerCommand::WriteSettings {
                rows,
                file_base: base,
            },
            None,
            self.at,
        );
        events.extend(self.pump());
        events
    }

    fn assert_only_allowed(&self) {
        for line in self.board.lines() {
            assert!(
                allowed_smoothie_line(&line),
                "an unexpected line {line:?} was sent"
            );
        }
    }
}

fn written(events: &[Event]) -> (Vec<(SettingKey, WriteOutcome)>, Option<String>) {
    for e in events {
        if let Event::FileSettingsWritten { results, file, .. } = e {
            return (
                results
                    .iter()
                    .map(|r| (r.key.clone(), r.outcome.clone()))
                    .collect(),
                file.as_ref().map(|f| f.text.clone()),
            );
        }
    }
    panic!("no FileSettingsWritten in {events:?}");
}

fn failed(events: &[Event]) -> Option<(ErrorCode, String)> {
    events.iter().find_map(|e| match e {
        Event::SettingsWriteFailed { code, text } => Some((*code, text.clone())),
        _ => None,
    })
}

fn logged(events: &[Event]) -> Vec<(String, String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::FileSettingLogged { key, old, new, .. } => {
                Some((key.to_string(), old.to_string(), new.to_string()))
            }
            _ => None,
        })
        .collect()
}

fn outcome_of(results: &[(SettingKey, WriteOutcome)], key: &SettingKey) -> WriteOutcome {
    results.iter().find(|(k, _)| k == key).unwrap().1.clone()
}

// ---------------------------------------------------------------------------------------------
// S10b-C2, C3: the dialogue
// ---------------------------------------------------------------------------------------------

#[test]
fn s10b_c03_one_config_set_and_one_config_get_per_changed_key_a_backup_first_nothing_else() {
    let mut s = sm();
    let (hash, events) = s.read();
    assert!(matches!(
        &events[0],
        Event::FileSettingsRead {
            source: SettingsSource::SmoothieConfig,
            cause: None,
            ..
        }
    ));
    assert_eq!(s.board.lines(), ["cat /sd/config"], "a read is one cat");
    let events = s.write(
        vec![
            row(sk("alpha_steps_per_mm"), "100.5"),
            row(sk("beta_steps_per_mm"), "80"), // same: not sent
            row(sk("acceleration"), "2500"),
        ],
        Some(hash),
    );
    let lines = s.board.lines();
    assert_eq!(
        lines,
        [
            "cat /sd/config",
            "cat /sd/config",
            "config-set sd alpha_steps_per_mm 100.5",
            "config-get sd alpha_steps_per_mm",
            "config-set sd acceleration 2500",
            "config-get sd acceleration",
            "cat /sd/config",
        ]
    );
    s.assert_only_allowed();
    let (results, text) = written(&events);
    assert!(matches!(
        outcome_of(&results, &sk("alpha_steps_per_mm")),
        WriteOutcome::Written
    ));
    assert!(matches!(
        outcome_of(&results, &sk("acceleration")),
        WriteOutcome::Written
    ));
    assert!(matches!(
        outcome_of(&results, &sk("beta_steps_per_mm")),
        WriteOutcome::Unchanged
    ));
    // one log event per changed key, with old and new
    assert_eq!(
        logged(&events),
        [
            (
                "smoothie:alpha_steps_per_mm".to_owned(),
                "80".to_owned(),
                "100.5".to_owned()
            ),
            (
                "smoothie:acceleration".to_owned(),
                "3000".to_owned(),
                "2500".to_owned()
            ),
        ]
    );
    // the file the board holds now: only the two values changed, comments and spacing kept
    assert_eq!(
        String::from_utf8(s.board.config.clone()).unwrap(),
        SM_CONFIG
            .replace("alpha_steps_per_mm 80   #", "alpha_steps_per_mm 100.5   #")
            .replace("acceleration 3000 #", "acceleration 2500 #")
    );
    assert_eq!(text.unwrap().as_bytes(), s.board.config.as_slice());
    // the backup was complete and byte-identical BEFORE the first config-set
    let at_first = s
        .board
        .backup_at_first_set
        .clone()
        .expect("a config-set was sent");
    assert_eq!(
        at_first,
        vec![SM_CONFIG.as_bytes().to_vec()],
        "no backup, no write"
    );
    let baks = listing(&s.backups);
    assert_eq!(baks.len(), 1);
    assert!(baks.iter().next().unwrap().ends_with(".bak"));
    // no reset anywhere
    assert!(!lines.iter().any(|l| l.to_lowercase().contains("reset")));
}

#[test]
fn s10b_c03_the_same_value_writes_nothing_and_makes_no_backup() {
    let mut s = sm();
    let (hash, _) = s.read();
    let events = s.write(
        vec![
            row(sk("alpha_steps_per_mm"), "80.000"),
            row(sk("gamma_steps_per_mm"), "1600"),
        ],
        Some(hash),
    );
    assert!(s.board.sets().is_empty());
    assert!(!s.board.lines().iter().any(|l| l.starts_with("config-get")));
    assert!(logged(&events).is_empty());
    assert!(listing(&s.backups).is_empty(), "a backup for nothing");
    let (results, _) = written(&events);
    assert!(
        results
            .iter()
            .all(|(_, o)| matches!(o, WriteOutcome::Unchanged))
    );
}

#[test]
fn s10b_c03_an_error_answer_stops_the_sequence_and_says_which_rows_were_not_sent() {
    let mut s = sm();
    s.board.error_on = Some("acceleration".to_owned());
    let (hash, _) = s.read();
    let events = s.write(
        vec![
            row(sk("alpha_steps_per_mm"), "101"),
            row(sk("acceleration"), "2500"),
            row(sk("default_feed_rate"), "5000"),
            row(sk("gamma_steps_per_mm"), "800"),
        ],
        Some(hash),
    );
    s.assert_only_allowed();
    let sets = s.board.sets();
    assert_eq!(
        sets,
        [
            "config-set sd alpha_steps_per_mm 101",
            "config-set sd acceleration 2500"
        ],
        "nothing after the error"
    );
    let (results, _) = written(&events);
    assert!(matches!(
        outcome_of(&results, &sk("alpha_steps_per_mm")),
        WriteOutcome::Written
    ));
    match outcome_of(&results, &sk("acceleration")) {
        WriteOutcome::Refused { text } => {
            assert!(text.contains("error"), "{text}");
            assert!(
                text.contains(".bak") || text.contains("Backup"),
                "the backup is named: {text}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        outcome_of(&results, &sk("default_feed_rate")),
        WriteOutcome::NotSent
    ));
    assert!(matches!(
        outcome_of(&results, &sk("gamma_steps_per_mm")),
        WriteOutcome::NotSent
    ));
    // the key that went through is logged, the others are not
    assert_eq!(logged(&events).len(), 1);
}

#[test]
fn s10b_c03_a_read_back_that_differs_is_a_failure_and_stops_the_rest() {
    let mut s = sm();
    s.board.lie_on = Some("alpha_steps_per_mm".to_owned());
    let (hash, _) = s.read();
    let events = s.write(
        vec![
            row(sk("alpha_steps_per_mm"), "101"),
            row(sk("acceleration"), "2500"),
        ],
        Some(hash),
    );
    assert_eq!(s.board.sets(), ["config-set sd alpha_steps_per_mm 101"]);
    let (results, _) = written(&events);
    match outcome_of(&results, &sk("alpha_steps_per_mm")) {
        WriteOutcome::Refused { text } => assert!(text.contains("999"), "{text}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        outcome_of(&results, &sk("acceleration")),
        WriteOutcome::NotSent
    ));
    // a mismatched key is not logged as written
    assert!(logged(&events).is_empty(), "{:?}", logged(&events));
    // a read-back of a number in other digits is no mismatch
    let mut s = sm();
    let (hash, _) = s.read();
    let ev = s.write(vec![row(sk("alpha_steps_per_mm"), "100")], Some(hash));
    assert!(matches!(
        outcome_of(&written(&ev).0, &sk("alpha_steps_per_mm")),
        WriteOutcome::Written
    ));
}

#[test]
fn s10b_c02_a_file_changed_since_the_read_writes_nothing_and_makes_no_backup() {
    let mut s = sm();
    let (hash, _) = s.read();
    s.board.config = SM_CONFIG
        .replace("gamma_steps_per_mm 1600", "gamma_steps_per_mm 1601")
        .into_bytes();
    let before = s.board.config.clone();
    let events = s.write(vec![row(sk("alpha_steps_per_mm"), "101")], Some(hash));
    assert!(s.board.sets().is_empty());
    let (results, _) = written(&events);
    assert!(
        results
            .iter()
            .all(|(_, o)| matches!(o, WriteOutcome::Changed)),
        "{results:?}"
    );
    assert!(listing(&s.backups).is_empty());
    assert_eq!(s.board.config, before);
    // no base at all: refused with words, nothing sent but nothing either
    let mut s = sm();
    s.read();
    s.board.received.clear();
    let events = s.write(vec![row(sk("alpha_steps_per_mm"), "101")], None);
    assert!(failed(&events).is_some(), "{events:?}");
    assert!(s.board.lines().is_empty(), "{:?}", s.board.lines());
}

#[test]
fn s10b_c02_no_backup_no_write_when_the_backup_cannot_be_kept_or_does_not_read_back() {
    struct Bad {
        real: RealFs,
        mode: &'static str,
    }
    fn is_bak(p: &Path) -> bool {
        p.extension().is_some_and(|e| e == "bak")
    }
    impl FileSystem for Bad {
        fn read(&self, p: &Path) -> io::Result<Vec<u8>> {
            let mut bytes = self.real.read(p)?;
            if self.mode == "corrupt" && is_bak(p) {
                bytes[0] ^= 1;
            }
            if self.mode == "short" && is_bak(p) {
                bytes.pop();
            }
            Ok(bytes)
        }
        fn is_symlink(&self, p: &Path) -> io::Result<bool> {
            self.real.is_symlink(p)
        }
        fn create_dir_all(&self, p: &Path) -> io::Result<()> {
            if self.mode == "mkdir" {
                return Err(io::Error::from_raw_os_error(13));
            }
            self.real.create_dir_all(p)
        }
        fn write_new(&self, p: &Path, b: &[u8]) -> io::Result<()> {
            if self.mode == "full" && is_bak(p) {
                std::fs::write(p, &b[..b.len() / 2])?;
                return Err(io::Error::from_raw_os_error(28));
            }
            self.real.write_new(p, b)
        }
        fn copy_mode(&self, a: &Path, b: &Path) -> io::Result<()> {
            self.real.copy_mode(a, b)
        }
        fn rename(&self, a: &Path, b: &Path) -> io::Result<()> {
            self.real.rename(a, b)
        }
        fn sync_dir(&self, d: &Path) -> io::Result<()> {
            self.real.sync_dir(d)
        }
        fn remove(&self, p: &Path) -> io::Result<()> {
            self.real.remove(p)
        }
    }
    for mode in ["corrupt", "short", "mkdir", "full"] {
        let mut s = sm_with(SM_CONFIG, Some(Box::new(Bad { real: RealFs, mode })));
        let (hash, _) = s.read();
        let events = s.write(vec![row(sk("alpha_steps_per_mm"), "101")], Some(hash));
        assert!(failed(&events).is_some(), "{mode}: {events:?}");
        assert!(
            s.board.sets().is_empty(),
            "{mode}: a config-set went out without a backup"
        );
        assert_eq!(
            listing(&s.backups).len(),
            0,
            "{mode}: a false backup is left"
        );
    }
}

#[test]
fn s10b_c02_a_config_that_is_not_text_is_never_read_into_rows_or_written() {
    let mut s = sm();
    s.board.config = b"# caf\xe9 comment\r\nalpha_steps_per_mm 80\r\n".to_vec();
    let events = s.ctl.command(&ControllerCommand::ReadSettings, None, s.at);
    let mut events = events;
    events.extend(s.pump());
    match &events[0] {
        Event::FileSettingsRead {
            table, file, cause, ..
        } => {
            assert!(table.is_empty() && file.is_none());
            assert!(cause.as_deref().is_some_and(|c| !c.is_empty()));
        }
        other => panic!("{other:?}"),
    }
    // and a write with a base hash of anything sends no config-set
    let base = hash_of(b"anything");
    let events = s.write(vec![row(sk("alpha_steps_per_mm"), "81")], Some(base));
    assert!(failed(&events).is_some());
    assert!(s.board.sets().is_empty());
}

#[test]
fn s10b_c03_rows_the_file_cannot_take_are_refused_before_any_byte_but_the_cat() {
    // a pin, an unknown key, a key twice, a value that is not a number
    let text = "alpha_step_pin 2.0\r\nacceleration 3000\r\nacceleration 3500\r\ndefault_feed_rate fast\r\nalpha_steps_per_mm 80\r\n";
    for key in [
        "alpha_step_pin",
        "acceleration",
        "default_feed_rate",
        "nothing_here",
    ] {
        let mut s = sm_with(text, None);
        let (hash, _) = s.read();
        let events = s.write(vec![row(sk(key), "5")], Some(hash));
        assert!(s.board.sets().is_empty(), "{key}: sent a config-set");
        assert!(
            listing(&s.backups).is_empty(),
            "{key}: a backup for a refused row"
        );
        let refused = failed(&events).is_some()
            || written(&events)
                .0
                .iter()
                .all(|(_, o)| matches!(o, WriteOutcome::Refused { .. }));
        assert!(refused, "{key}: {events:?}");
    }
    // a refused row next to a good one: the good one goes, the other is reported per row
    let mut s = sm_with(text, None);
    let (hash, _) = s.read();
    let events = s.write(
        vec![
            row(sk("alpha_step_pin"), "5"),
            row(sk("alpha_steps_per_mm"), "81"),
        ],
        Some(hash),
    );
    assert_eq!(s.board.sets(), ["config-set sd alpha_steps_per_mm 81"]);
    let (results, _) = written(&events);
    assert!(matches!(
        outcome_of(&results, &sk("alpha_step_pin")),
        WriteOutcome::Refused { .. }
    ));
    assert!(matches!(
        outcome_of(&results, &sk("alpha_steps_per_mm")),
        WriteOutcome::Written
    ));
}

#[test]
fn s10b_c03_a_lost_link_writes_nothing_before_and_stops_the_write_in_flight() {
    // before a write: the link is down
    let mut s = sm();
    s.ctl.link(false);
    s.board.received.clear();
    let ev = s.ctl.command(
        &ControllerCommand::WriteSettings {
            rows: vec![row(sk("alpha_steps_per_mm"), "81")],
            file_base: Some(hash_of(b"x")),
        },
        None,
        s.at,
    );
    assert!(failed(&ev).is_some(), "{ev:?}");
    let adv = s.ctl.advance(&[], s.at);
    assert!(adv.write.is_empty(), "bytes after a write on a lost link");
    assert!(s.board.received.is_empty());
    let ev = s.ctl.command(&ControllerCommand::ReadSettings, None, s.at);
    assert!(matches!(
        &ev[0],
        Event::FileSettingsRead {
            file: None,
            cause: Some(_),
            ..
        }
    ));
    assert!(s.ctl.advance(&[], s.at).write.is_empty());

    // in flight: the link goes after the first config-set was sent
    let mut s = sm();
    let (hash, _) = s.read();
    let mut events = s.ctl.command(
        &ControllerCommand::WriteSettings {
            rows: vec![
                row(sk("alpha_steps_per_mm"), "81"),
                row(sk("acceleration"), "2000"),
            ],
            file_base: Some(hash),
        },
        None,
        s.at,
    );
    // step by step: cat, answer, config-set (out), then the link goes
    let mut feed = Vec::new();
    for _ in 0..3 {
        let adv = s.ctl.advance(&feed, s.at);
        events.extend(adv.events);
        feed = s.board.take(&adv.write);
    }
    assert_eq!(s.board.sets().len(), 1, "{:?}", s.board.lines());
    events.extend(s.ctl.link(false));
    let (results, _) = written(&events);
    assert!(
        matches!(
            outcome_of(&results, &sk("acceleration")),
            WriteOutcome::NotSent
        ),
        "{results:?}"
    );
    // the late answers of the lost link do not send the second key
    let adv = s.ctl.advance(&feed, s.at);
    assert!(adv.write.is_empty(), "a byte after the link was lost");
    assert_eq!(s.board.sets().len(), 1);
    s.assert_only_allowed();
}

#[test]
fn s10b_c03_no_answer_ends_the_write_after_the_timeout_without_a_further_byte() {
    let mut s = sm();
    let (hash, _) = s.read();
    s.board.silent = true;
    let mut events = s.ctl.command(
        &ControllerCommand::WriteSettings {
            rows: vec![row(sk("alpha_steps_per_mm"), "81")],
            file_base: Some(hash),
        },
        None,
        s.at,
    );
    let adv = s.ctl.advance(&[], s.at);
    events.extend(adv.events);
    s.board.take(&adv.write);
    s.at += Duration::from_secs(31);
    let adv = s.ctl.advance(&[], s.at);
    events.extend(adv.events);
    assert!(adv.write.is_empty());
    assert!(failed(&events).is_some(), "{events:?}");
    assert!(s.board.sets().is_empty());
    // a read that gets no answer says so, too
    let mut s = sm();
    s.board.silent = true;
    let mut ev = s.ctl.command(&ControllerCommand::ReadSettings, None, s.at);
    let adv = s.ctl.advance(&[], s.at);
    s.board.take(&adv.write);
    s.at += Duration::from_secs(31);
    ev.extend(s.ctl.advance(&[], s.at).events);
    assert!(
        ev.iter().any(|e| matches!(
            e,
            Event::FileSettingsRead {
                file: None,
                cause: Some(_),
                ..
            }
        )),
        "{ev:?}"
    );
}

#[test]
fn s10b_c07_stop_sends_m112_only_and_no_reset_and_nothing_with_the_link_down() {
    let mut s = sm();
    s.ctl.command(&ControllerCommand::Stop, None, s.at);
    let adv = s.ctl.advance(&[], s.at);
    assert_eq!(adv.write, b"M112\r\n", "Stop is M112 (ADR xc9v decision 6)");
    s.ctl.link(false);
    s.ctl.command(&ControllerCommand::Stop, None, s.at);
    assert!(s.ctl.advance(&[], s.at).write.is_empty());
    // Stop in the middle of a write: M112 goes out, nothing else new is invented
    let mut s = sm();
    let (hash, _) = s.read();
    s.ctl.command(
        &ControllerCommand::WriteSettings {
            rows: vec![
                row(sk("alpha_steps_per_mm"), "81"),
                row(sk("acceleration"), "2000"),
            ],
            file_base: Some(hash),
        },
        None,
        s.at,
    );
    let adv = s.ctl.advance(&[], s.at);
    let reply = s.board.take(&adv.write);
    s.ctl.command(&ControllerCommand::Stop, None, s.at);
    let adv = s.ctl.advance(&reply, s.at);
    s.board.take(&adv.write);
    s.pump();
    assert!(
        s.board.lines().iter().any(|l| l == "M112"),
        "{:?}",
        s.board.lines()
    );
    s.assert_only_allowed();
}

// ---------------------------------------------------------------------------------------------
// Duet: the config.g file protocol with real temporary files (S10c-C3, C4, C8)
// ---------------------------------------------------------------------------------------------

struct Tmp {
    dir: tempfile::TempDir,
    cfg: PathBuf,
    backups: PathBuf,
}

fn tmp_with(bytes: &[u8]) -> Tmp {
    let dir = tempfile::tempdir().unwrap();
    let sys = dir.path().join("sys");
    std::fs::create_dir(&sys).unwrap();
    let cfg = sys.join("config.g");
    std::fs::write(&cfg, bytes).unwrap();
    let backups = dir.path().join("state").join("backups").join("duet");
    Tmp { dir, cfg, backups }
}

fn store_with(t: &Tmp, fs: Box<dyn FileSystem>) -> IniStore {
    IniStore::for_source(
        SettingsSource::DuetConfigG,
        fs,
        t.cfg.clone(),
        t.backups.clone(),
    )
}

fn store(t: &Tmp) -> IniStore {
    store_with(t, Box::new(RealFs))
}

fn sys_listing(t: &Tmp) -> BTreeSet<String> {
    listing(t.cfg.parent().unwrap())
}

#[test]
fn s10c_c04_a_write_changes_one_parameters_bytes_keeps_a_verified_backup_mode_and_no_temp() {
    for mode in [0o640, 0o600, 0o644, 0o444] {
        let t = tmp_with(DU_CONFIG.as_bytes());
        std::fs::write(t.cfg.parent().unwrap().join("override.g"), "M92 X85\r\n").unwrap();
        std::fs::set_permissions(&t.cfg, std::fs::Permissions::from_mode(mode)).unwrap();
        let s = store(&t);
        let read = s.read().unwrap();
        assert_eq!(read.text, DU_CONFIG);
        let w = s
            .write(
                &[row(dk("M92", 'Y'), "81.5")],
                Some(&read.hash),
                "20261215T101530Z",
            )
            .unwrap();
        let expected = DU_CONFIG.replace("M92 X80 Y80 Z400", "M92 X80 Y81.5 Z400");
        assert_eq!(
            std::fs::read_to_string(&t.cfg).unwrap(),
            expected,
            "{mode:o}"
        );
        let backup = w.backup.expect("a backup");
        assert_eq!(backup.parent().unwrap(), t.backups);
        assert_eq!(std::fs::read(&backup).unwrap(), DU_CONFIG.as_bytes());
        assert_eq!(
            sys_listing(&t),
            BTreeSet::from(["config.g".to_owned(), "override.g".to_owned()]),
            "only config.g is touched, no temp left"
        );
        assert_eq!(
            std::fs::read_to_string(t.cfg.parent().unwrap().join("override.g")).unwrap(),
            "M92 X85\r\n",
            "the override file is never written"
        );
        assert_eq!(
            std::fs::metadata(&t.cfg).unwrap().permissions().mode() & 0o7777,
            mode,
            "mode bits kept"
        );
        assert_eq!(w.file.text, expected);
        assert_eq!(w.file.hash, hash_of(expected.as_bytes()));
        assert_eq!(w.taken.len(), 1);
    }
}

#[test]
fn s10c_c03_a_file_changed_since_the_read_is_refused_and_a_same_value_writes_nothing() {
    let t = tmp_with(DU_CONFIG.as_bytes());
    let s = store(&t);
    let read = s.read().unwrap();
    // same value: nothing, no backup, same inode
    let w = s
        .write(&[row(dk("M92", 'X'), "80.0")], Some(&read.hash), "S")
        .unwrap();
    assert!(w.backup.is_none() && w.taken.is_empty());
    assert!(!t.backups.exists());
    // someone edits the file
    std::fs::write(&t.cfg, DU_CONFIG.replace("M203 X6000", "M203 X7000")).unwrap();
    let err = s
        .write(&[row(dk("M92", 'X'), "81")], Some(&read.hash), "S")
        .unwrap_err();
    assert!(matches!(err, FileError::Changed(_)), "{err:?}");
    assert_eq!(
        std::fs::read_to_string(&t.cfg).unwrap(),
        DU_CONFIG.replace("M203 X6000", "M203 X7000")
    );
    assert!(!t.backups.exists(), "no backup for a refused write");
    // a held line refuses the whole write before any backup
    std::fs::write(&t.cfg, "M92 X80 Y80\nM92 X90\n").unwrap();
    let read = s.read().unwrap();
    let err = s
        .write(&[row(dk("M92", 'X'), "81")], Some(&read.hash), "S")
        .unwrap_err();
    assert!(matches!(err, FileError::Rows(_)), "{err:?}");
    assert!(!t.backups.exists());
}

#[test]
fn s10c_c03_a_symbolic_link_is_not_replaced_and_a_stale_temp_never_leads_a_write_elsewhere() {
    let t = tmp_with(DU_CONFIG.as_bytes());
    let real = t.dir.path().join("real.g");
    std::fs::rename(&t.cfg, &real).unwrap();
    std::os::unix::fs::symlink(&real, &t.cfg).unwrap();
    let s = store(&t);
    let read = s.read().unwrap();
    let err = s
        .write(&[row(dk("M92", 'X'), "81")], Some(&read.hash), "S")
        .unwrap_err();
    assert!(matches!(err, FileError::Symlink(_)), "{err:?}");
    assert_eq!(std::fs::read_to_string(&real).unwrap(), DU_CONFIG);
    assert!(
        std::fs::symlink_metadata(&t.cfg)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    // a temp name that is a link to a file elsewhere: the write does not write through it
    let t = tmp_with(DU_CONFIG.as_bytes());
    let victim = t.dir.path().join("victim.txt");
    std::fs::write(&victim, "precious").unwrap();
    std::os::unix::fs::symlink(&victim, t.cfg.parent().unwrap().join("config.g.curvyo-tmp"))
        .unwrap();
    let s = store(&t);
    let read = s.read().unwrap();
    let _ = s.write(&[row(dk("M92", 'X'), "81")], Some(&read.hash), "S");
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    assert!(
        !sys_listing(&t).iter().any(|n| n.ends_with(".curvyo-tmp")),
        "{:?}",
        sys_listing(&t)
    );
}

/// A file system that fails one step.
struct FailAt {
    real: RealFs,
    op: &'static str,
}

fn is_bak(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "bak")
}

impl FileSystem for FailAt {
    fn read(&self, p: &Path) -> io::Result<Vec<u8>> {
        self.real.read(p)
    }
    fn is_symlink(&self, p: &Path) -> io::Result<bool> {
        self.real.is_symlink(p)
    }
    fn create_dir_all(&self, p: &Path) -> io::Result<()> {
        self.real.create_dir_all(p)
    }
    fn write_new(&self, p: &Path, b: &[u8]) -> io::Result<()> {
        let op = if is_bak(p) {
            "write_backup"
        } else {
            "write_temp"
        };
        if self.op == op {
            return Err(io::Error::from_raw_os_error(28));
        }
        if self.op == "partial_temp" && !is_bak(p) {
            std::fs::write(p, &b[..b.len() / 2])?;
            return Err(io::Error::from_raw_os_error(28));
        }
        self.real.write_new(p, b)
    }
    fn copy_mode(&self, a: &Path, b: &Path) -> io::Result<()> {
        if self.op == "copy_mode" {
            return Err(io::Error::from_raw_os_error(1));
        }
        self.real.copy_mode(a, b)
    }
    fn rename(&self, a: &Path, b: &Path) -> io::Result<()> {
        if self.op == "rename" {
            return Err(io::Error::from_raw_os_error(18));
        }
        self.real.rename(a, b)
    }
    fn sync_dir(&self, d: &Path) -> io::Result<()> {
        self.real.sync_dir(d)
    }
    fn remove(&self, p: &Path) -> io::Result<()> {
        self.real.remove(p)
    }
}

#[test]
fn s10c_c04_every_failing_step_leaves_the_original_byte_for_byte_and_no_temp() {
    for op in [
        "write_backup",
        "write_temp",
        "partial_temp",
        "copy_mode",
        "rename",
    ] {
        let t = tmp_with(DU_CONFIG.as_bytes());
        let s = store_with(&t, Box::new(FailAt { real: RealFs, op }));
        let read = s.read().unwrap();
        let err = s
            .write(&[row(dk("M92", 'X'), "81")], Some(&read.hash), "S")
            .unwrap_err();
        assert!(
            matches!(err, FileError::Backup(_) | FileError::Replace(..)),
            "{op}: {err:?}"
        );
        assert_eq!(std::fs::read(&t.cfg).unwrap(), DU_CONFIG.as_bytes(), "{op}");
        assert_eq!(
            sys_listing(&t),
            BTreeSet::from(["config.g".to_owned()]),
            "{op}: a temp is left"
        );
        if op == "write_backup" {
            assert!(listing(&t.backups).is_empty(), "{op}: a false backup");
        }
    }
}

/// A file system whose second read of `main` (the read-back after the rename) differs.
struct Liar {
    real: RealFs,
    main: PathBuf,
    reads: AtomicUsize,
}

impl FileSystem for Liar {
    fn read(&self, p: &Path) -> io::Result<Vec<u8>> {
        let mut bytes = self.real.read(p)?;
        if p == self.main && self.reads.fetch_add(1, Ordering::SeqCst) >= 1 {
            bytes.extend_from_slice(b"; tampered\n");
        }
        Ok(bytes)
    }
    fn is_symlink(&self, p: &Path) -> io::Result<bool> {
        self.real.is_symlink(p)
    }
    fn create_dir_all(&self, p: &Path) -> io::Result<()> {
        self.real.create_dir_all(p)
    }
    fn write_new(&self, p: &Path, b: &[u8]) -> io::Result<()> {
        self.real.write_new(p, b)
    }
    fn copy_mode(&self, a: &Path, b: &Path) -> io::Result<()> {
        self.real.copy_mode(a, b)
    }
    fn rename(&self, a: &Path, b: &Path) -> io::Result<()> {
        self.real.rename(a, b)
    }
    fn sync_dir(&self, d: &Path) -> io::Result<()> {
        self.real.sync_dir(d)
    }
    fn remove(&self, p: &Path) -> io::Result<()> {
        self.real.remove(p)
    }
}

fn liar_store(t: &Tmp) -> IniStore {
    store_with(
        t,
        Box::new(Liar {
            real: RealFs,
            main: t.cfg.clone(),
            reads: AtomicUsize::new(0),
        }),
    )
}

#[test]
fn s10c_c04_a_file_that_reads_back_different_is_a_failure_and_the_state_is_the_new_file_with_a_backup()
 {
    let t = tmp_with(DU_CONFIG.as_bytes());
    let s = liar_store(&t);
    let read = s.read().unwrap(); // load #1 (an honest read)
    let _ = read;
    // the Liar counts reads of main: the read above was #0, the write's load is #1 ... so build a
    // fresh liar that is honest for exactly the load of the write.
    let s = liar_store(&t);
    let hash = hash_of(DU_CONFIG.as_bytes());
    let err = s
        .write(
            &[row(dk("M92", 'X'), "81")],
            Some(&hash),
            "20261215T101530Z",
        )
        .unwrap_err();
    let FileError::ReadBack(_, backup) = &err else {
        panic!("{err:?}")
    };
    // State: the file was already replaced (not restored), the backup is the original.
    assert_eq!(
        std::fs::read_to_string(&t.cfg).unwrap(),
        DU_CONFIG.replace("M92 X80", "M92 X81"),
        "after a failed read-back the new file stays in place"
    );
    assert_eq!(listing(&t.backups).len(), 1);
    assert_eq!(
        std::fs::read(t.backups.join(backup)).unwrap(),
        DU_CONFIG.as_bytes()
    );
    assert_eq!(sys_listing(&t), BTreeSet::from(["config.g".to_owned()]));
    // The text the owner gets names the backup.
    assert!(err.to_string().contains(".bak"), "{err}");
}

/// FINDING (if it fails): S10c-C4 says a read-back mismatch is a failure "with the backup's
/// path"; the failure names only the backup's file name, and the owner does not learn which
/// folder holds it.
#[test]
fn s10c_c04_the_read_back_failure_names_the_backups_path_not_only_its_name() {
    let t = tmp_with(DU_CONFIG.as_bytes());
    let s = liar_store(&t);
    let hash = hash_of(DU_CONFIG.as_bytes());
    let err = s
        .write(
            &[row(dk("M92", 'X'), "81")],
            Some(&hash),
            "20261215T101530Z",
        )
        .unwrap_err();
    assert!(
        err.to_string().contains(t.backups.to_str().unwrap()),
        "the folder of the backup is not named: {err}"
    );
}

/// FINDING (if it fails): after a read-back mismatch the file on the machine HAS changed (the
/// new text stays), but the connector reports a plain failure: no `FileSettingLogged`, so
/// `admin.log` has no line for a changed settings file.
#[test]
fn s10c_c04_a_changed_file_after_a_failed_read_back_is_still_logged() {
    let t = tmp_with(DU_CONFIG.as_bytes());
    let fs = FileSettings::new(SettingsSource::DuetConfigG, Some(liar_store(&t)), stamp());
    let hash = hash_of(DU_CONFIG.as_bytes());
    let events = fs.write(&[row(dk("M92", 'X'), "81")], Some(&hash), None);
    assert!(failed(&events).is_some(), "{events:?}");
    assert_ne!(
        std::fs::read_to_string(&t.cfg).unwrap(),
        DU_CONFIG,
        "the file did change"
    );
    assert!(
        !logged(&events).is_empty(),
        "the file changed on the machine and no admin.log line is made: {events:?}"
    );
}

// --- overrides (S10c-C2), include following ------------------------------------------------

fn notes_of(t: &Tmp) -> Vec<(String, String)> {
    let fs = FileSettings::new(SettingsSource::DuetConfigG, Some(store(t)), stamp());
    match fs.read() {
        Event::FileSettingsRead { notes, .. } => notes
            .into_iter()
            .map(|n| (n.key.to_string(), n.text))
            .collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn s10c_c02_an_override_file_is_named_and_never_written_and_the_row_stays_writable() {
    let t = tmp_with(DU_CONFIG.as_bytes());
    let over = t.cfg.parent().unwrap().join("override.g");
    std::fs::write(&over, "M92 X85\r\nM203 Z99\r\n").unwrap();
    let notes = notes_of(&t);
    let x = notes
        .iter()
        .find(|(k, _)| k == "duet:M92.X")
        .expect("a note under M92 X");
    assert!(x.1.contains("override.g") && x.1.contains("85"), "{}", x.1);
    assert!(x.1.contains("may not be the one that runs"), "{}", x.1);
    assert!(notes.iter().any(|(k, _)| k == "duet:M203.Z"));
    assert!(!notes.iter().any(|(k, _)| k == "duet:M92.Y"), "{notes:?}");
    // write: allowed, shown, the other file untouched
    let s = store(&t);
    let read = s.read().unwrap();
    s.write(&[row(dk("M92", 'X'), "81")], Some(&read.hash), "S")
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&over).unwrap(),
        "M92 X85\r\nM203 Z99\r\n"
    );
    // M501 names config-override.g
    let t = tmp_with(b"M92 X80\nM501\n");
    std::fs::write(
        t.cfg.parent().unwrap().join("config-override.g"),
        "M92 X90\n",
    )
    .unwrap();
    let notes = notes_of(&t);
    assert!(
        notes
            .iter()
            .any(|(k, n)| k == "duet:M92.X" && n.contains("config-override.g")),
        "{notes:?}"
    );
}

#[test]
fn s10c_c02_an_include_of_the_file_itself_makes_no_note() {
    // `M98 P"config.g"` includes itself: it must not report every row as set again by config.g
    let t = tmp_with(b"M92 X80\nM98 P\"config.g\"\n");
    let notes = notes_of(&t);
    assert!(
        !notes.iter().any(|(_, n)| n.contains("config.g")),
        "the file overrides itself: {notes:?}"
    );
}

#[test]
fn s10c_c02_includes_out_of_the_folder_and_links_elsewhere_are_not_followed() {
    // a path out of the folder, an absolute path and a link to a file elsewhere are not followed
    let t = tmp_with(b"M92 X80\nM98 P\"../outside.g\"\nM98 P\"/etc/passwd\"\nM98 P\"link.g\"\n");
    std::fs::write(t.dir.path().join("outside.g"), "M92 X5\n").unwrap();
    let elsewhere = t.dir.path().join("elsewhere.txt");
    std::fs::write(&elsewhere, "M92 X7\n").unwrap();
    std::os::unix::fs::symlink(&elsewhere, t.cfg.parent().unwrap().join("link.g")).unwrap();
    let notes = notes_of(&t);
    assert!(
        !notes.iter().any(|(_, n)| n.contains("outside.g")),
        "{notes:?}"
    );
    assert!(
        !notes.iter().any(|(_, n)| n.contains("link.g")),
        "a link out of the folder is followed: {notes:?}"
    );
    // a missing include is no error and no note
    let t = tmp_with(b"M92 X80\nM98 P\"nothing.g\"\n");
    assert!(notes_of(&t).is_empty());
}

/// An override that runs BEFORE the line of config.g does not override it; a note that says
/// "may not be the one that runs" is still the cautious word, so this is only checked not to
/// hide the row or make it read-only.
#[test]
fn s10c_c02_an_include_before_the_line_leaves_the_row_writable() {
    let t = tmp_with(b"M98 P\"early.g\"\nM92 X80\n");
    std::fs::write(t.cfg.parent().unwrap().join("early.g"), "M92 X85\n").unwrap();
    let s = store(&t);
    let read = s.read().unwrap();
    let w = s
        .write(&[row(dk("M92", 'X'), "81")], Some(&read.hash), "S")
        .unwrap();
    assert_eq!(w.file.text, "M98 P\"early.g\"\nM92 X81\n");
}

// --- the Duet controller: the one request it ever sends ------------------------------------

#[test]
fn s10c_c08_the_duet_controller_sends_the_stop_request_only_and_reads_its_file_without_a_byte() {
    let t = tmp_with(DU_CONFIG.as_bytes());
    let mut c = DuetController::new("duet-test", "192.168.1.50", Some(store(&t)), stamp());
    c.link(true);
    let ev = c.command(&ControllerCommand::ReadSettings, None, Duration::ZERO);
    assert!(matches!(
        &ev[0],
        Event::FileSettingsRead {
            source: SettingsSource::DuetConfigG,
            file: Some(_),
            ..
        }
    ));
    // The link's own poll opens the session (S3j-C10); a read adds nothing to it.
    let first = String::from_utf8(c.advance(&[], Duration::ZERO).write).unwrap();
    assert!(
        first.starts_with("GET /rr_connect?password=reprap HTTP/1.1\r\nHost: 192.168.1.50\r\n"),
        "a read puts a request on the link: {first}"
    );
    assert_eq!(first.matches("GET ").count(), 1);
    let hash = hash_of(DU_CONFIG.as_bytes());
    let ev = c.command(
        &ControllerCommand::WriteSettings {
            rows: vec![row(dk("M92", 'X'), "81")],
            file_base: Some(hash),
        },
        None,
        Duration::ZERO,
    );
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::FileSettingsWritten { .. })),
        "{ev:?}"
    );
    assert!(
        c.advance(&[], Duration::ZERO).write.is_empty(),
        "a write puts bytes on the link"
    );
    // whatever the Duet says that is no answer is not answered
    assert!(
        c.advance(b"HTTP/1.1 200 OK\r\n\r\n{}", Duration::ZERO)
            .write
            .is_empty()
    );
    c.command(&ControllerCommand::Stop, None, Duration::ZERO);
    // The Stop rides the session stream (S3j-C12): the session first, then `M112` with its key.
    let session = String::from_utf8(c.advance(&[], Duration::ZERO).write).unwrap();
    assert!(session.starts_with("GET /rr_connect?"), "{session}");
    let out = String::from_utf8(
        c.advance(
            b"HTTP/1.1 200 OK\r\nContent-Length: 24\r\n\r\n{\"err\":0,\"sessionKey\":7}",
            Duration::ZERO,
        )
        .write,
    )
    .unwrap();
    assert!(
        out.starts_with(
            "GET /rr_gcode?gcode=M112 HTTP/1.1\r\nHost: 192.168.1.50\r\nX-Session-Key: 7\r\n\r\n"
        ),
        "{out}"
    );
    assert_eq!(out.matches("GET ").count(), 1);
    assert!(!out.to_lowercase().contains("reset") && !out.contains("M999"));
    // no path configured: no rows, with the cause in words, and a write is refused
    let mut c = DuetController::new("duet-test", "h", None, stamp());
    let ev = c.command(&ControllerCommand::ReadSettings, None, Duration::ZERO);
    assert!(matches!(
        &ev[0],
        Event::FileSettingsRead {
            file: None,
            cause: Some(_),
            ..
        }
    ));
    let ev = c.command(
        &ControllerCommand::WriteSettings {
            rows: vec![row(dk("M92", 'X'), "81")],
            file_base: None,
        },
        None,
        Duration::ZERO,
    );
    assert!(failed(&ev).is_some());
}

// ---------------------------------------------------------------------------------------------
// The connector over the wire
// ---------------------------------------------------------------------------------------------

struct Dev {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    board: Arc<Mutex<BoardState>>,
    accepted: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Dev {
    /// A TCP double: with a `board` state it answers like a Smoothieware console, without it
    /// (a Duet) it answers as the virtual Duet does (`specs/bkdk` slice 3: the connector asks it
    /// for a session and the axes, and a Stop needs the session).
    fn start(config: Option<&str>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let board = Arc::new(Mutex::new(BoardState::new(config.unwrap_or(""))));
        let accepted = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, brd, acc, s) = (
            Arc::clone(&received),
            Arc::clone(&board),
            Arc::clone(&accepted),
            Arc::clone(&stop),
        );
        let answers = config.is_some();
        let thread = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                };
                acc.store(true, Ordering::SeqCst);
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_millis(5)))
                    .unwrap();
                let mut buf = [0_u8; 1024];
                let mut duet = (!answers).then(|| VirtualDuet::new(true));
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
                    if answers {
                        let reply = brd.lock().unwrap().take(&buf[..n]);
                        if !reply.is_empty() && stream.write_all(&reply).is_err() {
                            break;
                        }
                    }
                    if let Some(board) = duet.as_mut() {
                        board.receive(&buf[..n]);
                        let reply = board.advance(0.0);
                        if !reply.is_empty() && stream.write_all(&reply).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Self {
            port,
            received,
            board,
            accepted,
            stop,
            thread: Some(thread),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        self.received.lock().unwrap().clone()
    }

    fn lines(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.bytes())
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect()
    }

    fn sets(&self) -> Vec<String> {
        self.board.lock().unwrap().sets()
    }
}

impl Drop for Dev {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}

struct Rig {
    svc: svc_mod::Service,
    dev: Dev,
    owner: Connection,
    member: Connection,
    token: Token,
    files: tempfile::TempDir,
    cfg: PathBuf,
}

enum Kind {
    Smoothie,
    Duet,
}

fn rig(kind: Kind, locks: &[&str]) -> Rig {
    let files = tempfile::tempdir().unwrap();
    let cfg = files.path().join("config.g");
    let (dev, controller) = match kind {
        Kind::Smoothie => {
            let dev = Dev::start(Some(SM_CONFIG));
            let c = ControllerConfig::SmoothieTcp {
                host: "127.0.0.1".into(),
                port: u32::from(dev.port),
                config_file: "/sd/config".into(),
            };
            (dev, c)
        }
        Kind::Duet => {
            std::fs::write(&cfg, DU_CONFIG).unwrap();
            let dev = Dev::start(None);
            let c = ControllerConfig::DuetHttp {
                host: "127.0.0.1".into(),
                port: u32::from(dev.port),
                config_g: Some(cfg.to_string_lossy().into_owned()),
            };
            (dev, c)
        }
    };
    let svc = svc_mod::service();
    let mut first = svc.insecure();
    let mut config: ConnectorConfig = svc_mod::fake_config(20);
    config.name = "workshop-mill".into();
    config.format = 9;
    config.controller = controller;
    let applied = svc.apply(&mut first, config);
    let Message::ConfigApplied { token: Some(t) } = applied else {
        panic!("not applied: {applied:?}")
    };
    let token = Token::from_hex(t.expose()).unwrap();
    let mut owner = svc.login(&token);
    let (_t, member) = svc.pair(&mut owner, "Phone", Role::Member);
    let mut r = Rig {
        svc,
        dev,
        owner,
        member,
        token,
        files,
        cfg,
    };
    let until = Instant::now() + WAIT;
    while !r.dev.accepted.load(Ordering::SeqCst) {
        assert!(Instant::now() < until, "the connector never connected");
        std::thread::sleep(Duration::from_millis(10));
    }
    if !locks.is_empty() {
        // Locks are the connector's own: set from `curvyoctl` (a client that greets as one).
        let code = r.svc.issue(&mut r.owner, "curvyoctl@test", Role::Owner);
        let address = r.svc.address();
        let record = connect_as(ClientKind::Ctl, &address, PinMode::Capture, CONNECT_TIMEOUT)
            .unwrap()
            .pair(code.expose(), "curvyoctl@test", Instant::now() + WAIT)
            .unwrap();
        let (mut ctl, _) = open_paired_as(
            ClientKind::Ctl,
            &address,
            record.spki,
            &record.token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        let keys = locks
            .iter()
            .map(|k| SettingKey::from_str(k).unwrap())
            .collect();
        let a = ask(&mut ctl, &Message::LockSettings { keys, all: false });
        assert!(
            matches!(a, Message::SettingsLocks { .. }),
            "lock not set: {a:?}"
        );
    }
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

/// Reads until the answer carries the file (the link may take a moment to come up).
fn read_file(c: &mut Connection) -> Message {
    let until = Instant::now() + WAIT;
    loop {
        let m = ask(c, &Message::ReadSettings);
        if matches!(&m, Message::SettingsRead { file: Some(_), .. }) || Instant::now() > until {
            return m;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn hash_now(c: &mut Connection) -> FileHash {
    match read_file(c) {
        Message::SettingsRead { file: Some(f), .. } => f.hash,
        other => panic!("{other:?}"),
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

impl Rig {
    fn backups(&self) -> PathBuf {
        self.svc.dir.path().join("backups").join("workshop-mill")
    }
    fn duet_disk(&self) -> String {
        std::fs::read_to_string(&self.cfg).unwrap()
    }
    fn board_config(&self) -> String {
        String::from_utf8(self.dev.board.lock().unwrap().config.clone()).unwrap()
    }
}

fn results_of(m: &Message) -> Vec<(SettingKey, WriteOutcome)> {
    let Message::SettingsWritten { results, .. } = m else {
        panic!("{m:?}")
    };
    results
        .iter()
        .map(|r| (r.key.clone(), r.outcome.clone()))
        .collect()
}

#[test]
fn s10b_c04_the_owner_reads_a_member_reads_too_but_only_the_owner_writes() {
    let mut r = rig(Kind::Smoothie, &[]);
    for c in [&mut r.owner, &mut r.member] {
        let Message::SettingsRead {
            table,
            source,
            file,
            cause,
            ..
        } = read_file(c)
        else {
            panic!("no settings")
        };
        assert_eq!(source, SettingsSource::SmoothieConfig);
        assert_eq!(cause, None);
        assert_eq!(file.unwrap().text, SM_CONFIG);
        assert_eq!(
            table.get(&sk("alpha_steps_per_mm")).map(|t| t.as_str()),
            Some("80")
        );
    }
    let h = hash_now(&mut r.owner);
    let before = r.dev.lines();
    let a = write(
        &mut r.member,
        vec![row(sk("alpha_steps_per_mm"), "81")],
        Some(h),
    );
    assert_eq!(code(&a), Some(ErrorCode::OwnerRequired), "{a:?}");
    assert!(r.dev.sets().is_empty());
    assert_eq!(
        r.dev.lines(),
        before,
        "a member's write put a byte on the link"
    );
    assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
}

#[test]
fn s10b_c04_an_owner_write_goes_per_key_logs_one_line_per_key_and_a_locked_key_is_skipped() {
    let mut r = rig(Kind::Smoothie, &["smoothie:beta_steps_per_mm"]);
    let h = hash_now(&mut r.owner);
    let a = write(
        &mut r.owner,
        vec![
            row(sk("alpha_steps_per_mm"), "100"),
            row(sk("beta_steps_per_mm"), "90"), // locked
            row(sk("acceleration"), "2500"),
            row(sk("gamma_steps_per_mm"), "1600"), // same
        ],
        Some(h),
    );
    let results = results_of(&a);
    assert!(
        matches!(
            outcome_of(&results, &sk("alpha_steps_per_mm")),
            WriteOutcome::Written
        ),
        "{results:?}"
    );
    assert!(matches!(
        outcome_of(&results, &sk("beta_steps_per_mm")),
        WriteOutcome::Locked
    ));
    assert!(matches!(
        outcome_of(&results, &sk("acceleration")),
        WriteOutcome::Written
    ));
    assert!(matches!(
        outcome_of(&results, &sk("gamma_steps_per_mm")),
        WriteOutcome::Unchanged
    ));
    assert_eq!(
        r.dev.sets(),
        [
            "config-set sd alpha_steps_per_mm 100",
            "config-set sd acceleration 2500"
        ]
    );
    assert!(!r.board_config().contains("beta_steps_per_mm  90"));
    for l in r.dev.lines() {
        assert!(allowed_smoothie_line(&l), "{l}");
    }
    // admin.log: one line per changed key, with file, old, new and the backup's path
    let log = r.svc.file("admin.log");
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("smoothie:") && l.contains(".bak"))
        .collect();
    assert_eq!(lines.len(), 2, "{log}");
    for (k, old, new) in [
        ("smoothie:alpha_steps_per_mm", "80", "100"),
        ("smoothie:acceleration", "3000", "2500"),
    ] {
        let line = lines
            .iter()
            .find(|l| l.contains(k))
            .unwrap_or_else(|| panic!("{k} in {log}"));
        assert!(line.contains(old) && line.contains(new), "{line}");
        assert!(line.contains(".bak"), "the backup is named: {line}");
    }
    assert!(
        !log.contains("gamma_steps"),
        "an unchanged key is logged: {log}"
    );
    // the backup is the whole file as it was
    let baks = listing(&r.backups());
    assert_eq!(baks.len(), 1, "{baks:?}");
    assert_eq!(
        std::fs::read(r.backups().join(baks.iter().next().unwrap())).unwrap(),
        SM_CONFIG.as_bytes()
    );
}

#[test]
fn s10b_c04_a_write_without_a_file_base_is_refused_and_a_stale_base_is_changed() {
    let mut r = rig(Kind::Smoothie, &[]);
    let h = hash_now(&mut r.owner);
    let a = write(
        &mut r.owner,
        vec![row(sk("alpha_steps_per_mm"), "81")],
        None,
    );
    assert!(code(&a).is_some(), "{a:?}");
    assert!(r.dev.sets().is_empty());
    // the board's file moved on: every row is Changed
    r.dev.board.lock().unwrap().config = SM_CONFIG.replace("1600", "1700").into_bytes();
    let a = write(
        &mut r.owner,
        vec![row(sk("alpha_steps_per_mm"), "81")],
        Some(h),
    );
    assert!(
        results_of(&a)
            .iter()
            .all(|(_, o)| matches!(o, WriteOutcome::Changed)),
        "{a:?}"
    );
    assert!(r.dev.sets().is_empty());
}

fn motion_messages() -> Vec<(&'static str, Message)> {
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
        .map(|(n, j)| {
            (
                n,
                serde_json::from_str::<Message>(&j).unwrap_or_else(|e| panic!("{n}: {e}")),
            )
        })
        .collect()
}

/// The requests on the Duet link that are not the connector's own session and axes polls
/// (`rr_connect`, `rr_model`): what a read, a write or a refused message must not add.
fn commands(who: &str, bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes).into_owned();
    if who != "Duet" {
        return vec![text];
    }
    text.split("\r\n\r\n")
        .filter(|r| !r.trim().is_empty())
        .filter(|r| !r.starts_with("GET /rr_connect") && !r.starts_with("GET /rr_model"))
        .map(str::to_owned)
        .collect()
}

fn motion_refused(mut r: Rig, who: &str) {
    // let the link settle: reads first
    read_file(&mut r.owner);
    let before = commands(who, &r.dev.bytes());
    // Smoothieware takes jobs from `specs/bkdk` slice 3 (S3j-C1): its job messages are no motion
    // message any more (`smoothie_jobs_bkdk_s3j.rs`), the frame and the change guide stay refused.
    let takes_jobs = |name: &str| {
        (who == "Smoothieware" || who == "Duet")
            && matches!(
                name,
                "SubmitJob" | "JobChunk" | "Start" | "Pause" | "Resume"
            )
    };
    for _ in 0..3 {
        for (name, m) in motion_messages() {
            if takes_jobs(name) {
                continue;
            }
            let a = ask(&mut r.owner, &m);
            assert_eq!(
                code(&a),
                Some(ErrorCode::NotForController),
                "owner {name}: {a:?}"
            );
            if let Message::Error { message, .. } = &a {
                assert!(
                    message.contains(&format!("Not for {who} yet")),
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
    }
    // ArmJog is the input hook's, not a motion message: whatever it answers, no byte goes out
    let _ = ask(&mut r.owner, &Message::ArmJog);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(
        commands(who, &r.dev.bytes()),
        before,
        "a motion message put a byte on the link"
    );
    // settings still work afterwards
    let h = hash_now(&mut r.owner);
    let a = if who == "Smoothieware" {
        write(
            &mut r.owner,
            vec![row(sk("alpha_steps_per_mm"), "83")],
            Some(h),
        )
    } else {
        write(&mut r.owner, vec![row(dk("M92", 'X'), "83")], Some(h))
    };
    assert!(matches!(a, Message::SettingsWritten { .. }), "{a:?}");
}

#[test]
fn s10b_c07_every_motion_message_is_not_for_smoothieware_and_nothing_is_sent() {
    let r = rig(Kind::Smoothie, &[]);
    motion_refused(r, "Smoothieware");
}

#[test]
fn s10c_c08_every_motion_message_is_not_for_duet_and_nothing_is_sent() {
    let r = rig(Kind::Duet, &[]);
    motion_refused(r, "Duet");
}

fn stop_from(mut r: Rig, owner_expect: &str) {
    read_file(&mut r.owner);
    for c in [&mut r.owner, &mut r.member] {
        c.send(&Message::Stop).unwrap();
        let a = c.recv_message(Instant::now() + WAIT).unwrap();
        assert!(matches!(a, Message::Status { .. }), "{a:?}");
    }
    let until = Instant::now() + Duration::from_secs(5);
    while r.dev.lines().iter().filter(|l| l.contains("M112")).count() < 2 && Instant::now() < until
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    let lines = r.dev.lines();
    let stops = lines.iter().filter(|l| l.contains("M112")).count();
    assert!(stops >= 2, "one Stop each: {lines:?}");
    let text = String::from_utf8_lossy(&r.dev.bytes()).to_lowercase();
    assert!(
        !text.contains("reset") && !text.contains("m999") && !text.contains("m410"),
        "{text}"
    );
    let _ = owner_expect;
}

#[test]
fn s10b_c07_stop_from_owner_and_member_is_m112_and_no_reset() {
    let r = rig(Kind::Smoothie, &[]);
    stop_from(r, "M112");
    // (the lines of a Smoothie board are checked for the exact set in the controller-level tests)
}

#[test]
fn s10c_c08_stop_from_owner_and_member_is_one_request_each_and_nothing_else() {
    let r = rig(Kind::Duet, &[]);
    let dev_bytes = { stop_from_keep(r) };
    // every request on the link but the connector's own session and axes polls is the documented
    // Stop request, on the session stream (S3j-C12: the key, no `Connection: close`)
    let stops = commands("Duet", &dev_bytes);
    assert_eq!(stops.len(), 2, "{stops:?}");
    for req in stops {
        assert!(
            req.starts_with("GET /rr_gcode?gcode=M112 HTTP/1.1\r\n")
                && req.contains("X-Session-Key: ")
                && !req.contains("Connection: close"),
            "{req:?}"
        );
    }
}

fn stop_from_keep(mut r: Rig) -> Vec<u8> {
    read_file(&mut r.owner);
    for c in [&mut r.owner, &mut r.member] {
        c.send(&Message::Stop).unwrap();
        let a = c.recv_message(Instant::now() + WAIT).unwrap();
        assert!(matches!(a, Message::Status { .. }), "{a:?}");
    }
    let until = Instant::now() + Duration::from_secs(5);
    while String::from_utf8_lossy(&r.dev.bytes())
        .matches("rr_gcode")
        .count()
        < 2
        && Instant::now() < until
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    r.dev.bytes()
}

#[test]
fn s10c_c05_the_owner_reads_a_member_reads_too_a_member_write_changes_nothing() {
    let mut r = rig(Kind::Duet, &[]);
    for c in [&mut r.owner, &mut r.member] {
        let Message::SettingsRead {
            table,
            source,
            file,
            cause,
            ..
        } = read_file(c)
        else {
            panic!("no settings")
        };
        assert_eq!(source, SettingsSource::DuetConfigG);
        assert_eq!(cause, None);
        assert_eq!(file.unwrap().text, DU_CONFIG);
        assert_eq!(table.get(&dk("M92", 'X')).map(|t| t.as_str()), Some("80"));
    }
    assert!(
        commands("Duet", &r.dev.bytes()).is_empty(),
        "reading config.g sent a request to the Duet"
    );
    let h = hash_now(&mut r.owner);
    let a = write(&mut r.member, vec![row(dk("M92", 'X'), "81")], Some(h));
    assert_eq!(code(&a), Some(ErrorCode::OwnerRequired), "{a:?}");
    assert_eq!(r.duet_disk(), DU_CONFIG);
    assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
    assert!(commands("Duet", &r.dev.bytes()).is_empty());
}

#[test]
fn s10c_c05_an_owner_write_changes_one_parameter_logs_one_line_per_key_and_skips_a_locked_key() {
    let mut r = rig(Kind::Duet, &["duet:M203.X"]);
    let h = hash_now(&mut r.owner);
    let a = write(
        &mut r.owner,
        vec![
            row(dk("M92", 'X'), "81.5"),
            row(dk("M203", 'X'), "7000"), // locked
            row(dk("M201", 'Z'), "25"),
            row(dk("M92", 'Y'), "80.00"), // same
        ],
        Some(h),
    );
    let results = results_of(&a);
    assert!(
        matches!(outcome_of(&results, &dk("M92", 'X')), WriteOutcome::Written),
        "{results:?}"
    );
    assert!(matches!(
        outcome_of(&results, &dk("M203", 'X')),
        WriteOutcome::Locked
    ));
    assert!(matches!(
        outcome_of(&results, &dk("M201", 'Z')),
        WriteOutcome::Written
    ));
    assert!(matches!(
        outcome_of(&results, &dk("M92", 'Y')),
        WriteOutcome::Unchanged
    ));
    assert_eq!(
        r.duet_disk(),
        DU_CONFIG
            .replace("M92 X80 ", "M92 X81.5 ")
            .replace("M201 X500 Y500 Z20", "M201 X500 Y500 Z25")
    );
    let log = r.svc.file("admin.log");
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("duet:") && l.contains(".bak"))
        .collect();
    assert_eq!(lines.len(), 2, "{log}");
    for (k, old, new) in [("duet:M92.X", "80", "81.5"), ("duet:M201.Z", "20", "25")] {
        let line = lines
            .iter()
            .find(|l| l.contains(k))
            .unwrap_or_else(|| panic!("{k} in {log}"));
        assert!(line.contains(old) && line.contains(new), "{line}");
        assert!(line.contains("config.g") && line.contains(".bak"), "{line}");
    }
    let baks = listing(&r.backups());
    assert_eq!(baks.len(), 1, "{baks:?}");
    assert_eq!(
        std::fs::read(r.backups().join(baks.iter().next().unwrap())).unwrap(),
        DU_CONFIG.as_bytes()
    );
    // nothing was sent to the Duet, no temp left beside config.g
    assert!(commands("Duet", &r.dev.bytes()).is_empty());
    assert!(
        !listing(r.files.path())
            .iter()
            .any(|n| n.ends_with(".curvyo-tmp"))
    );
    // all rows locked: nothing is written, no second backup
    let h2 = hash_now(&mut r.owner);
    let before = r.duet_disk();
    let a = write(&mut r.owner, vec![row(dk("M203", 'X'), "9000")], Some(h2));
    assert!(
        results_of(&a)
            .iter()
            .all(|(_, o)| matches!(o, WriteOutcome::Locked))
    );
    assert_eq!(r.duet_disk(), before);
    assert_eq!(listing(&r.backups()).len(), 1);
}

#[test]
fn s10c_c05_a_write_without_a_file_base_a_stale_base_and_held_lines_change_nothing() {
    let mut r = rig(Kind::Duet, &[]);
    let h = hash_now(&mut r.owner);
    let a = write(&mut r.owner, vec![row(dk("M92", 'X'), "81")], None);
    assert!(code(&a).is_some(), "{a:?}");
    assert_eq!(r.duet_disk(), DU_CONFIG);
    std::fs::write(&r.cfg, DU_CONFIG.replace("Z180", "Z181")).unwrap();
    let a = write(&mut r.owner, vec![row(dk("M92", 'X'), "81")], Some(h));
    assert!(
        results_of(&a)
            .iter()
            .all(|(_, o)| matches!(o, WriteOutcome::Changed)),
        "{a:?}"
    );
    assert_eq!(r.duet_disk(), DU_CONFIG.replace("Z180", "Z181"));
    assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
    // a repeated code is held: the answer is an error, nothing changes
    std::fs::write(&r.cfg, "M92 X80 Y80\nM92 X90\n").unwrap();
    let h = hash_now(&mut r.owner);
    let a = write(&mut r.owner, vec![row(dk("M92", 'X'), "81")], Some(h));
    assert!(code(&a).is_some(), "{a:?}");
    assert_eq!(r.duet_disk(), "M92 X80 Y80\nM92 X90\n");
}

#[test]
fn s10c_c05_a_missing_or_binary_config_g_says_why_and_a_write_is_refused() {
    let mut r = rig(Kind::Duet, &[]);
    std::fs::remove_file(&r.cfg).unwrap();
    let Message::SettingsRead {
        table, cause, file, ..
    } = ask(&mut r.owner, &Message::ReadSettings)
    else {
        panic!()
    };
    assert!(table.is_empty() && file.is_none());
    assert!(cause.is_some_and(|c| c.contains("config.g")));
    std::fs::write(&r.cfg, b"\xff\xfe\x00 M92 X1").unwrap();
    let Message::SettingsRead { table, cause, .. } = ask(&mut r.owner, &Message::ReadSettings)
    else {
        panic!()
    };
    assert!(table.is_empty() && cause.is_some());
    let a = write(
        &mut r.owner,
        vec![row(dk("M92", 'X'), "81")],
        Some(hash_of(b"x")),
    );
    assert!(code(&a).is_some(), "{a:?}");
    assert_eq!(std::fs::read(&r.cfg).unwrap(), b"\xff\xfe\x00 M92 X1");
}

// ---------------------------------------------------------------------------------------------
// Config format 9 (S10b-C7, S10c-C8)
// ---------------------------------------------------------------------------------------------

#[test]
fn s10bc_config_format_9_round_trips_and_formats_1_to_8_still_load() {
    let smoothie = "format = 9\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"smoothie-tcp\"\nhost = \"192.168.1.40\"\nport = 23\n";
    let c = config_file::parse(smoothie).unwrap();
    assert_eq!(c.format, 9);
    assert!(matches!(
        &c.controller,
        ControllerConfig::SmoothieTcp { host, port: 23, config_file } if host == "192.168.1.40" && config_file == "/sd/config"
    ));
    assert_eq!(c.needed_format(), 9);
    assert_eq!(config_file::parse(&config_file::to_text(&c)).unwrap(), c);
    // a non-default config file path survives, the default is left out
    let own = smoothie.to_owned() + "config_file = \"/sd/config.txt\"\n";
    let c = config_file::parse(&own).unwrap();
    assert!(config_file::to_text(&c).contains("/sd/config.txt"));
    assert_eq!(config_file::parse(&config_file::to_text(&c)).unwrap(), c);
    assert!(!config_file::to_text(&config_file::parse(smoothie).unwrap()).contains("config_file"));

    let serial = "format = 9\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"smoothie-serial\"\nport = \"/dev/ttyACM0\"\nbaud = 115200\n";
    let c = config_file::parse(serial).unwrap();
    assert!(matches!(
        &c.controller,
        ControllerConfig::SmoothieSerial { baud: 115_200, .. }
    ));
    assert_eq!(config_file::parse(&config_file::to_text(&c)).unwrap(), c);

    let duet = "format = 9\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"duet-http\"\nhost = \"duet.local\"\nconfig_g = \"/opt/dsf/sd/sys/config.g\"\n";
    let c = config_file::parse(duet).unwrap();
    let ControllerConfig::DuetHttp {
        host,
        port,
        config_g,
    } = &c.controller
    else {
        panic!("{:?}", c.controller)
    };
    assert_eq!((host.as_str(), *port), ("duet.local", 80));
    assert_eq!(config_g.as_deref(), Some("/opt/dsf/sd/sys/config.g"));
    assert_eq!(config_file::parse(&config_file::to_text(&c)).unwrap(), c);
    // no config_g: loads, absent after a round trip
    let bare = duet.replace("config_g = \"/opt/dsf/sd/sys/config.g\"\n", "");
    let c = config_file::parse(&bare).unwrap();
    assert!(!config_file::to_text(&c).contains("config_g"));

    // a lock on a smoothie or duet key needs format 9
    let locked = "format = 5\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"fake\"\nlines_per_second = 20\n\n[locks]\n\"smoothie:alpha_steps_per_mm\" = {}\n";
    if let Ok(c) = config_file::parse(locked) {
        assert_eq!(c.needed_format(), 9);
    }
    let locked = locked.replace("smoothie:alpha_steps_per_mm", "duet:M92.X");
    if let Ok(c) = config_file::parse(&locked) {
        assert_eq!(c.needed_format(), 9);
    }
    // a newer format is refused in words, 9 itself is current
    assert!(config_file::parse(&smoothie.replace("format = 9", "format = 12")).is_err());

    // formats 1 to 8 still load
    for (format, extra) in [
        (1, "kind = \"fake\"\nlines_per_second = 20\n"),
        (2, "kind = \"hpgl-serial\"\nport = \"/dev/ttyUSB0\"\n"),
        (3, "kind = \"grbl-tcp\"\nhost = \"10.0.0.2\"\nport = 23\n"),
        (4, "kind = \"fake\"\nlines_per_second = 20\n"),
        (5, "kind = \"fake\"\nlines_per_second = 20\n"),
        (6, "kind = \"fake\"\nlines_per_second = 20\n"),
        (7, "kind = \"fake\"\nlines_per_second = 20\n"),
        (
            8,
            "kind = \"linuxcnc-rsh\"\nport = 5007\nini = \"/home/cnc/mill.ini\"\n",
        ),
    ] {
        let text = format!(
            "format = {format}\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\n{extra}"
        );
        let c = config_file::parse(&text).unwrap_or_else(|e| panic!("format {format}: {e}"));
        assert_eq!(c.format, format, "format {format}");
        assert_eq!(
            config_file::parse(&config_file::to_text(&c)).unwrap(),
            c,
            "format {format}"
        );
    }
}

#[test]
fn s10bc_config_paths_and_hosts_are_validated() {
    let base = |controller: &str| {
        format!("format = 9\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\n{controller}\n")
    };
    for bad in [
        "kind = \"duet-http\"\nhost = \"d\"\nconfig_g = \"relative.g\"",
        "kind = \"duet-http\"\nhost = \"d\"\nconfig_g = \"./config.g\"",
        "kind = \"duet-http\"\nhost = \"d\"\nconfig_g = \"/sd/../etc/passwd\"",
        "kind = \"duet-http\"\nhost = \"d\"\nconfig_g = \"/sd/config.g/\"",
        "kind = \"duet-http\"\nhost = \"d\"\nconfig_g = \"/sd/con\\nfig.g\"",
        "kind = \"duet-http\"\nhost = \"d\"\nconfig_g = \"\"",
        "kind = \"duet-http\"\nhost = \"d e\"",
        "kind = \"duet-http\"\nhost = \"d\"\nport = 0",
        "kind = \"duet-http\"\nhost = \"d\"\nport = 70000",
        "kind = \"smoothie-tcp\"\nhost = \"\"\nport = 23",
        "kind = \"smoothie-tcp\"\nhost = \"h\"\nport = 0",
        "kind = \"smoothie-tcp\"\nhost = \"h\"\nport = 23\nconfig_file = \"config\"",
        "kind = \"smoothie-tcp\"\nhost = \"h\"\nport = 23\nconfig_file = \"/sd/../x\"",
        "kind = \"smoothie-tcp\"\nhost = \"h\"\nport = 23\nconfig_file = \"/sd/a b\"",
        "kind = \"smoothie-tcp\"\nhost = \"h\"\nport = 23\nconfig_file = \"/sd/a\\nreset\"",
        "kind = \"smoothie-tcp\"\nhost = \"h\"\nport = 23\nconfig_file = \"/sd/a;b\"",
        "kind = \"smoothie-tcp\"\nhost = \"h\"\nport = 23\nconfig_file = \"/sd/a#b\"",
        "kind = \"smoothie-serial\"\nport = \"\"",
        "kind = \"smoothie-serial\"\nport = \"/dev/ttyACM0\"\nbaud = 0",
    ] {
        assert!(config_file::parse(&base(bad)).is_err(), "accepted: {bad}");
    }
    for good in [
        "kind = \"duet-http\"\nhost = \"duet.local\"",
        "kind = \"duet-http\"\nhost = \"duet.local\"\nport = 8080\nconfig_g = \"/a/b/config.g\"",
        "kind = \"smoothie-tcp\"\nhost = \"192.168.1.9\"\nport = 23\nconfig_file = \"/sd/config.txt\"",
    ] {
        assert!(config_file::parse(&base(good)).is_ok(), "{good}");
    }
}
