//! Slice 10b at the connector: Smoothieware as a controller kind with its settings in its `config`
//! file (ADR xc9v). The hub is driven directly; the board is a recording double that answers the
//! console lines of `smoothie/console.rs`. Those words are unverified (S10b-C5's live half and
//! S10b-C6 are `[sim #58]`: not covered: simulator not integrated); only our own parsing is tested.
#![allow(clippy::unwrap_used)]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use curvyo_connector_core::ini::FileHash;
use curvyo_connector_core::{
    ClientKind, ErrorCode, Message, Peer, Role, SettingKey, SettingWrite, WriteOutcome, WriteValue,
    admit,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubSettings, Origin, ReadStart, SmoothieLink, SmoothieSettings,
    TcpSettings, WriteStart,
};
use curvyo_connector_io::settings_file::hash_of;

const CONFIG: &str = "# board\nalpha_steps_per_mm 80 # x\nacceleration 3000\nalpha_step_pin 2.0\nbeta_steps_per_mm 80\n";
const LINK: &str = "10.0.0.7:23";

fn key(text: &str) -> SettingKey {
    format!("smoothie:{text}").parse().unwrap()
}

fn row(k: &str, v: &str) -> SettingWrite {
    SettingWrite {
        key: key(k),
        value: WriteValue::new(v).unwrap(),
        base: None,
    }
}

/// The board: what it holds, what it was sent, and how it misbehaves.
#[derive(Default)]
struct Board {
    config: String,
    received: Vec<String>,
    pending: Vec<u8>,
    /// The next `config-set` of this key answers an error.
    error_on: Option<String>,
    /// The `config-get` of this key answers this value whatever was set.
    wrong_read: Option<(String, String)>,
    /// Checked at the first `config-set`: does the backup exist, with these bytes.
    backups: Option<PathBuf>,
    backup_at_first_set: Option<Vec<u8>>,
    silent: bool,
}

impl Board {
    fn new() -> Self {
        Self {
            config: CONFIG.to_owned(),
            ..Self::default()
        }
    }

    fn answer(&mut self, written: &[u8]) -> Vec<u8> {
        self.pending.extend_from_slice(written);
        let mut out = String::new();
        while let Some(at) = self.pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=at).collect();
            let line = String::from_utf8(line).unwrap().trim_end().to_owned();
            self.received.push(line.clone());
            if self.silent {
                continue;
            }
            let words: Vec<&str> = line.split(' ').collect();
            match words.as_slice() {
                ["cat", _] => {
                    out.push_str(&self.config);
                    out.push_str("ok\r\n");
                }
                ["config-set", "sd", k, v] => {
                    if self.backup_at_first_set.is_none()
                        && let Some(dir) = &self.backups
                    {
                        let found = std::fs::read_dir(dir)
                            .ok()
                            .and_then(|mut d| d.next())
                            .and_then(|e| std::fs::read(e.unwrap().path()).ok());
                        self.backup_at_first_set = Some(found.unwrap_or_default());
                    }
                    if self.error_on.as_deref() == Some(k) {
                        out.push_str("error: could not set the value\r\nok\r\n");
                        continue;
                    }
                    let mut lines: Vec<String> = self.config.lines().map(str::to_owned).collect();
                    for l in &mut lines {
                        if l.split(' ').next() == Some(k) {
                            *l = l.replacen(l.split(' ').nth(1).unwrap(), v, 1);
                        }
                    }
                    self.config = lines.join("\n") + "\n";
                    out.push_str("ok\r\n");
                }
                ["config-get", "sd", k] => {
                    let value = match &self.wrong_read {
                        Some((wk, wv)) if wk == k => wv.clone(),
                        _ => self
                            .config
                            .lines()
                            .find(|l| l.split(' ').next() == Some(k))
                            .and_then(|l| l.split(' ').nth(1))
                            .unwrap_or("?")
                            .to_owned(),
                    };
                    let _ = write!(out, "{k} is set to {value}\r\nok\r\n");
                }
                _ => {}
            }
        }
        out.into_bytes()
    }
}

struct Rig {
    dir: tempfile::TempDir,
    hub: Hub,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let identity = curvyo_connector_io::identity::load_or_create(dir.path()).unwrap();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Smoothie(SmoothieSettings {
                link: SmoothieLink::Tcp(TcpSettings {
                    host: "10.0.0.7".into(),
                    port: 23,
                    spindle: false,
                    timing: Timing::default(),
                }),
                config_file: "/sd/config".into(),
            }),
            require_local_start: false,
            connector_name: "Test laser".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    Rig { dir, hub }
}

impl Rig {
    fn up(&self) {
        self.hub.attach_linked(LINK, Instant::now());
    }

    fn backups(&self) -> PathBuf {
        curvyo_connector_io::machine_dir::path_of(self.dir.path(), "backups")
    }

    /// Runs the exchange until the answer is there; `at` moves the clock from the start.
    fn pump(&self, rx: &Receiver<Message>, board: &mut Board, step: Duration) -> Message {
        let start = Instant::now();
        let mut reply = Vec::new();
        for i in 0..400_u32 {
            let now = start + step * i;
            let out = self.hub.exchange(&reply, now);
            reply = board.answer(&out.write);
            if let Ok(m) = rx.try_recv() {
                return m;
            }
        }
        panic!("no answer; the board received {:?}", board.received);
    }

    fn read(&self, board: &mut Board) -> Message {
        match self.hub.read_settings(Instant::now()) {
            ReadStart::Answer(m) => *m,
            ReadStart::Wait(rx) => self.pump(&rx, board, Duration::from_millis(10)),
        }
    }

    fn write(&self, board: &mut Board, rows: Vec<SettingWrite>, base: Option<FileHash>) -> Message {
        match self
            .hub
            .write_settings(rows, None, base, "Laptop", Instant::now())
        {
            WriteStart::Answer(m) => *m,
            WriteStart::Wait(rx) => self.pump(&rx, board, Duration::from_millis(10)),
        }
    }
}

fn base_of(m: &Message) -> FileHash {
    let Message::SettingsRead { file, .. } = m else {
        panic!("{m:?}");
    };
    file.as_ref().unwrap().hash.clone()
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
fn s10b_c01_a_read_is_one_cat_and_the_rows_are_the_file() {
    let rig = rig();
    let mut board = Board::new();
    // Without a link there is nothing to read, and the cause says so.
    let Message::SettingsRead {
        table, cause, file, ..
    } = rig.read(&mut board)
    else {
        panic!()
    };
    assert!(table.is_empty() && file.is_none());
    assert_eq!(cause.unwrap(), "Smoothieware is not connected");
    assert_eq!(board.received, Vec::<String>::new());
    rig.up();
    let m = rig.read(&mut board);
    assert_eq!(board.received, ["cat /sd/config"]);
    let Message::SettingsRead {
        table,
        file,
        source,
        cause,
        ..
    } = m
    else {
        panic!()
    };
    assert_eq!(
        source,
        curvyo_connector_core::SettingsSource::SmoothieConfig
    );
    assert!(cause.is_none());
    let file = file.unwrap();
    assert_eq!(file.text, CONFIG);
    assert_eq!(file.hash, hash_of(CONFIG.as_bytes()));
    assert_eq!(
        table.get(&key("alpha_steps_per_mm")).unwrap().as_str(),
        "80"
    );
    assert_eq!(table.get(&key("alpha_step_pin")).unwrap().as_str(), "2.0");
}

#[test]
fn s10b_c02_nothing_is_sent_before_confirm_and_a_verified_backup_comes_before_the_first_key() {
    let rig = rig();
    rig.up();
    let mut board = Board::new();
    board.backups = Some(rig.backups());
    let m = rig.read(&mut board);
    // Idle turns send nothing: the diff is shown with zero bytes on the wire.
    for i in 0..5 {
        let out = rig
            .hub
            .exchange(&[], Instant::now() + Duration::from_secs(i));
        assert_eq!(out.write, Vec::<u8>::new());
    }
    assert_eq!(board.received.len(), 1);
    let answer = rig.write(
        &mut board,
        vec![row("alpha_steps_per_mm", "80.5")],
        Some(base_of(&m)),
    );
    assert_eq!(
        results(&answer),
        [(
            "smoothie:alpha_steps_per_mm".to_owned(),
            WriteOutcome::Written
        )]
    );
    // The backup held the bytes of the file read, when the first key went out.
    assert_eq!(
        board.backup_at_first_set.as_deref(),
        Some(CONFIG.as_bytes())
    );
    let names: Vec<_> = std::fs::read_dir(rig.backups())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 1);
    assert!(
        names[0].starts_with("config.") && names[0].to_ascii_lowercase().ends_with(".bak"),
        "{names:?}"
    );
}

#[test]
fn s10b_c02_no_backup_no_write() {
    let rig = rig();
    rig.up();
    let mut board = Board::new();
    let m = rig.read(&mut board);
    // `backups` is a file, so the folder cannot be made.
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(rig.dir.path(), "backups"),
        "in the way",
    )
    .unwrap();
    let answer = rig.write(
        &mut board,
        vec![row("acceleration", "2500")],
        Some(base_of(&m)),
    );
    let Message::Error { message, .. } = answer else {
        panic!("{answer:?}")
    };
    assert!(
        message.starts_with("No backup, so nothing was written"),
        "{message}"
    );
    assert!(!board.received.iter().any(|l| l.starts_with("config-set")));
}

#[test]
fn s10b_c03_one_config_set_and_one_config_get_per_changed_key_and_no_reset() {
    let rig = rig();
    rig.up();
    let mut board = Board::new();
    let m = rig.read(&mut board);
    let answer = rig.write(
        &mut board,
        vec![
            row("alpha_steps_per_mm", "80.5"),
            row("acceleration", "2500"),
            row("beta_steps_per_mm", "80"),
        ],
        Some(base_of(&m)),
    );
    let got = results(&answer);
    assert_eq!(got[0].1, WriteOutcome::Written);
    assert_eq!(got[1].1, WriteOutcome::Written);
    // The third row is the value the file already has: nothing is sent for it.
    assert_eq!(got[2].1, WriteOutcome::Unchanged);
    assert_eq!(
        board.received,
        [
            "cat /sd/config",
            "cat /sd/config",
            "config-set sd alpha_steps_per_mm 80.5",
            "config-get sd alpha_steps_per_mm",
            "config-set sd acceleration 2500",
            "config-get sd acceleration",
            "cat /sd/config",
        ]
    );
    let Message::SettingsWritten { table, file, .. } = answer else {
        panic!()
    };
    assert_eq!(table.get(&key("acceleration")).unwrap().as_str(), "2500");
    assert!(file.unwrap().text.contains("acceleration 2500"));
    // No reset, no halt, nothing else: every line is one of the three console commands.
    assert!(board.received.iter().all(|l| l.starts_with("cat ")
        || l.starts_with("config-set sd ")
        || l.starts_with("config-get sd ")));
}

#[test]
fn s10b_c03_a_read_back_that_differs_and_an_error_stop_the_sequence() {
    let rig = rig();
    rig.up();
    let mut board = Board::new();
    board.wrong_read = Some(("alpha_steps_per_mm".into(), "80".into()));
    let m = rig.read(&mut board);
    let answer = rig.write(
        &mut board,
        vec![
            row("alpha_steps_per_mm", "80.5"),
            row("acceleration", "2500"),
        ],
        Some(base_of(&m)),
    );
    let got = results(&answer);
    assert!(
        matches!(&got[0].1, WriteOutcome::Refused { text } if text.starts_with("alpha_steps_per_mm reads back 80, sent 80.5. Write stopped. Backup: config.")),
        "{got:?}"
    );
    assert_eq!(got[1].1, WriteOutcome::NotSent);
    assert!(
        !board
            .received
            .iter()
            .any(|l| l.contains("acceleration 2500"))
    );
    // An error from the console stops it the same way, and the keys before it stay taken.
    let rig = self::rig();
    rig.up();
    let mut board = Board::new();
    board.error_on = Some("acceleration".into());
    let m = rig.read(&mut board);
    let answer = rig.write(
        &mut board,
        vec![
            row("alpha_steps_per_mm", "81"),
            row("acceleration", "2500"),
            row("beta_steps_per_mm", "81"),
        ],
        Some(base_of(&m)),
    );
    let got = results(&answer);
    assert_eq!(got[0].1, WriteOutcome::Written);
    assert!(
        matches!(&got[1].1, WriteOutcome::Refused { text } if text.starts_with("error: could not set the value."))
    );
    assert_eq!(got[2].1, WriteOutcome::NotSent);
    assert!(
        !board
            .received
            .iter()
            .any(|l| l.contains("beta_steps_per_mm 81"))
    );
}

#[test]
fn s10b_c03_a_file_changed_since_the_read_is_refused_and_no_key_is_sent() {
    let rig = rig();
    rig.up();
    let mut board = Board::new();
    let m = rig.read(&mut board);
    board.config = board.config.replace("3000", "3100");
    let answer = rig.write(
        &mut board,
        vec![row("acceleration", "2500")],
        Some(base_of(&m)),
    );
    assert_eq!(results(&answer)[0].1, WriteOutcome::Changed);
    assert!(!board.received.iter().any(|l| l.starts_with("config-set")));
    // A write without the base is refused before any byte.
    let before = board.received.len();
    let answer = rig.write(&mut board, vec![row("acceleration", "2500")], None);
    assert!(matches!(answer, Message::Error { .. }), "{answer:?}");
    assert_eq!(board.received.len(), before);
}

#[test]
fn s10b_c04_locks_ranges_pins_the_owner_rule_and_the_log() {
    let rig = rig();
    rig.up();
    let mut board = Board::new();
    let m = rig.read(&mut board);
    let ctl = Peer::new("curvyoctl@test", Role::Owner);
    let origin = Origin {
        kind: ClientKind::Ctl,
        local: true,
    };
    let locked = rig
        .hub
        .lock_settings(vec![key("beta_steps_per_mm")], false, &ctl, origin);
    assert!(matches!(locked, Message::SettingsLocks { .. }));
    let answer = rig.write(
        &mut board,
        vec![
            row("beta_steps_per_mm", "90"),
            row("acceleration", "0"),
            row("alpha_step_pin", "3.1"),
            row("alpha_steps_per_mm", "82"),
        ],
        Some(base_of(&m)),
    );
    let got = results(&answer);
    assert_eq!(got[0].1, WriteOutcome::Locked);
    assert!(matches!(&got[1].1, WriteOutcome::Refused { text } if text.starts_with("More than 0")));
    assert!(
        matches!(&got[2].1, WriteOutcome::Refused { .. }),
        "a pin is not a setting: {got:?}"
    );
    assert_eq!(got[3].1, WriteOutcome::Written);
    let log = std::fs::read_to_string(rig.dir.path().join("admin.log")).unwrap();
    let line = log.lines().find(|l| l.contains("setting-written")).unwrap();
    assert!(
        line.contains("smoothie:alpha_steps_per_mm")
            && line.contains("80 -> 82")
            && line.contains("/sd/config")
            && line.contains(
                &std::path::Path::new("backups")
                    .join("config.")
                    .to_string_lossy()
                    .into_owned()
            ),
        "{line}"
    );
    // Only an owner writes.
    let write_message = Message::WriteSettings {
        rows: vec![row("acceleration", "2500")],
        reason: None,
        file_base: None,
    };
    let mode = curvyo_connector_core::Mode::Configured;
    assert_eq!(
        admit(mode, Some(Role::Member), &write_message),
        Err(ErrorCode::OwnerRequired)
    );
}

#[test]
fn s10b_c07_only_stop_is_sent_and_every_motion_is_refused_with_no_byte() {
    let rig = rig();
    rig.up();
    let now = Instant::now();
    for message in [
        Message::Home,
        Message::JogStop,
        Message::ReadPoints,
        Message::MovePath { legs: vec![] },
    ] {
        // (Pause is a job control from `specs/bkdk` slice 3, S3j-C1: it is not in this list.)
        let answer = rig.hub.stop_only_answer(&message, now).unwrap();
        assert!(
            matches!(&answer, Message::Error { code: ErrorCode::NotForController, message } if message == "Not for Smoothieware yet"),
            "{answer:?}"
        );
    }
    assert!(matches!(
        rig.hub.stop_only_answer(&Message::Stop, now),
        Some(Message::Status { .. })
    ));
    let sent = String::from_utf8(rig.hub.exchange(&[], now).write).unwrap();
    assert_eq!(sent, "M112\r\n");
    // A lost link writes nothing, and the controller stays for the next read.
    rig.hub.lose(LINK, "gone".into(), now);
    assert_eq!(rig.hub.exchange(&[], now).write, Vec::<u8>::new());
    let mut board = Board::new();
    let Message::SettingsRead { cause, .. } = rig.read(&mut board) else {
        panic!()
    };
    assert_eq!(cause.unwrap(), "Smoothieware is not connected");
}

#[test]
fn s10b_c07_a_board_that_does_not_answer_ends_the_read_and_a_lost_link_ends_a_write() {
    let rig = rig();
    rig.up();
    let mut board = Board::new();
    board.silent = true;
    let ReadStart::Wait(rx) = rig.hub.read_settings(Instant::now()) else {
        panic!()
    };
    let m = rig.pump(&rx, &mut board, Duration::from_secs(5));
    let Message::SettingsRead { cause, table, .. } = m else {
        panic!("{m:?}")
    };
    assert!(table.is_empty());
    assert_eq!(cause.unwrap(), "Smoothieware did not answer");
    // A write in flight when the link goes: the connection waiting gets an answer.
    let rig = self::rig();
    rig.up();
    let mut board = Board::new();
    let m = rig.read(&mut board);
    let WriteStart::Wait(rx) = rig.hub.write_settings(
        vec![row("acceleration", "2500")],
        None,
        Some(base_of(&m)),
        "Laptop",
        Instant::now(),
    ) else {
        panic!()
    };
    rig.hub.lose(LINK, "gone".into(), Instant::now());
    let answer = rx.try_recv().unwrap();
    assert!(matches!(answer, Message::Error { .. }), "{answer:?}");
    assert!(!board.received.iter().any(|l| l.starts_with("config-set")));
}

#[test]
fn s10b_c07_the_fixture_config_reads_and_the_kind_is_its_own() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    for (name, kind) in [
        ("connector_smoothie_tcp.toml", "smoothie-tcp"),
        ("connector_smoothie_serial.toml", "smoothie-serial"),
    ] {
        let text = std::fs::read_to_string(dir.join(name)).unwrap();
        let config = curvyo_connector_io::config_file::parse(&text).unwrap();
        assert_eq!(config.machines[0].controller.kind(), kind);
        assert!(matches!(
            curvyo_connector_io::controllers::controller_for(
                &config.machines[0].controller,
                Timing::default()
            ),
            ControllerChoice::Smoothie(_)
        ));
    }
}
