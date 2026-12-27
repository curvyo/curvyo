//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slices 10b and 10c (S10b-C7, S10c-C8) for
//! `curvyoctl settings get|set|export|import|diff` on a Smoothieware board (a line-oriented TCP
//! double with a state that records every line) and on a Duet (a `config.g` on the connector's
//! host, a TCP listener that records every byte): the diff first, nothing written without
//! `--yes`, export then import of the same file writes nothing, an edited export shows exactly
//! the edited key, hostile values and hostile import files cannot inject anything.
#![allow(
    clippy::needless_pass_by_value,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::assert_is_empty,
    clippy::type_complexity,
    dead_code
)]

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod common;

use common::{Computer, Connector, WAIT, computer, connector};

const SM_CONFIG: &str = "# Smoothie config\nalpha_steps_per_mm 80   # X steps\nbeta_steps_per_mm  80\t# Y steps\ngamma_steps_per_mm 1600\nalpha_step_pin 2.0^\ndefault_feed_rate 4000\nacceleration 3000 # mm/s2\nuart0.baud_rate 115200\n";

const DU_CONFIG: &str = "; Duet config\nG21\nM550 P\"a;b\"  ; name\nM92 X80 Y80 Z400 E420:420  ; steps\nM203 X6000 Y6000 Z180\nM201 X500 Y500 Z20\nM208 X0 Y0 Z0 S1\nM208 X300 Y200\n";

/// A Smoothie console with a state, or (without a config) a plain recorder.
struct Dev {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    config: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn value_range(config: &[u8], key: &str) -> Option<std::ops::Range<usize>> {
    let blank = |b: u8| b == b' ' || b == b'\t';
    let mut at = 0;
    for line in config.split_inclusive(|b| *b == b'\n') {
        let body = line.iter().position(|b| !blank(*b)).unwrap_or(line.len());
        if line[body..].starts_with(key.as_bytes())
            && line.get(body + key.len()).is_some_and(|b| blank(*b))
        {
            let mut from = body + key.len();
            while line.get(from).is_some_and(|b| blank(*b)) {
                from += 1;
            }
            let mut to = from;
            while line
                .get(to)
                .is_some_and(|b| !blank(*b) && *b != b'#' && *b != b'\r' && *b != b'\n')
            {
                to += 1;
            }
            return Some(at + from..at + to);
        }
        at += line.len();
    }
    None
}

impl Dev {
    fn start(config: Option<&str>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let cfg = Arc::new(Mutex::new(config.unwrap_or("").as_bytes().to_vec()));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, c, s) = (Arc::clone(&received), Arc::clone(&cfg), Arc::clone(&stop));
        let answers = config.is_some();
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
                let mut pending: Vec<u8> = Vec::new();
                let mut buf = [0_u8; 1024];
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
                    if !answers {
                        continue;
                    }
                    pending.extend_from_slice(&buf[..n]);
                    while let Some(at) = pending.iter().position(|b| *b == b'\n') {
                        let line: Vec<u8> = pending.drain(..=at).collect();
                        let line = String::from_utf8_lossy(&line).trim().to_owned();
                        let words: Vec<&str> = line.split(' ').collect();
                        let mut cfg = c.lock().unwrap();
                        let reply: Vec<u8> = match words.as_slice() {
                            ["cat", _] => {
                                let mut o = cfg.clone();
                                o.extend_from_slice(b"ok\r\n");
                                o
                            }
                            ["config-set", "sd", key, value] => {
                                if let Some(r) = value_range(&cfg, key) {
                                    cfg.splice(r, value.bytes());
                                }
                                b"ok\r\n".to_vec()
                            }
                            ["config-get", "sd", key] => {
                                let v = value_range(&cfg, key)
                                    .map(|r| String::from_utf8_lossy(&cfg[r]).into_owned())
                                    .unwrap_or_default();
                                format!("{key} is set to {v}\r\nok\r\n").into_bytes()
                            }
                            _ => b"ok\r\n".to_vec(),
                        };
                        drop(cfg);
                        if stream.write_all(&reply).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Self {
            port,
            received,
            config: cfg,
            stop,
            thread: Some(thread),
        }
    }

    /// What the connector sent, but for the Duet link's own session and axes polls (`rr_connect`,
    /// `rr_model`, `specs/bkdk` slice 3): what a read, a write or an export must not add.
    fn lines(&self) -> Vec<String> {
        let text = String::from_utf8_lossy(&self.received.lock().unwrap()).into_owned();
        let kept: Vec<&str> = text
            .split("\r\n\r\n")
            .filter(|r| !r.starts_with("GET /rr_connect") && !r.starts_with("GET /rr_model"))
            .collect();
        kept.join("\r\n\r\n")
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect()
    }

    fn sets(&self) -> Vec<String> {
        self.lines()
            .into_iter()
            .filter(|l| l.starts_with("config-set"))
            .collect()
    }

    fn board(&self) -> String {
        String::from_utf8(self.config.lock().unwrap().clone()).unwrap()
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
    marc: Computer,
    connector: Connector,
    dev: Dev,
    files: tempfile::TempDir,
    cfg: PathBuf,
}

enum Kind {
    Smoothie,
    Duet(&'static str),
}

fn rig(kind: Kind) -> Rig {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    let files = tempfile::tempdir().unwrap();
    let cfg = files.path().join("config.g");
    let (dev, controller) = match kind {
        Kind::Smoothie => {
            let dev = Dev::start(Some(SM_CONFIG));
            let c = format!(
                "kind = \"smoothie-tcp\"\nhost = \"127.0.0.1\"\nport = {}\n",
                dev.port
            );
            (dev, c)
        }
        Kind::Duet(text) => {
            std::fs::write(&cfg, text).unwrap();
            let dev = Dev::start(None);
            let c = format!(
                "kind = \"duet-http\"\nhost = \"127.0.0.1\"\nport = {}\nconfig_g = \"{}\"\n",
                dev.port,
                cfg.display()
            );
            (dev, c)
        }
    };
    std::fs::write(
        &marc.config,
        format!(
            "format = 9\nname = \"workshop-mill\"\nowner = \"Marc\"\n\n[controller]\n{controller}"
        ),
    )
    .unwrap();
    marc.setup(&connector);
    let until = Instant::now() + WAIT;
    loop {
        if marc.run(&["settings", "get"]).code == 0 {
            break;
        }
        assert!(Instant::now() < until, "the connector never read settings");
        std::thread::sleep(Duration::from_millis(20));
    }
    Rig {
        marc,
        connector,
        dev,
        files,
        cfg,
    }
}

impl Rig {
    fn backups(&self) -> Vec<String> {
        let dir = self
            .connector
            .dir
            .path()
            .join("backups")
            .join("workshop-mill");
        std::fs::read_dir(dir)
            .map(|rd| {
                rd.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn backup_bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(
            self.connector
                .dir
                .path()
                .join("backups")
                .join("workshop-mill")
                .join(name),
        )
        .unwrap()
    }

    fn file(&self, name: &str, text: &str) -> String {
        let p = self.files.path().join(name);
        std::fs::write(&p, text).unwrap();
        p.display().to_string()
    }

    fn duet_disk(&self) -> String {
        std::fs::read_to_string(&self.cfg).unwrap()
    }
}

// ---------------------------------------------------------------------------------------------
// Smoothieware
// ---------------------------------------------------------------------------------------------

#[test]
fn s10b_c07_get_prints_rows_and_sends_nothing_but_the_cat() {
    let mut r = rig(Kind::Smoothie);
    let out = r.marc.ok(&["settings", "get"]);
    for line in [
        "smoothie:alpha_steps_per_mm=80",
        "smoothie:beta_steps_per_mm=80",
        "smoothie:gamma_steps_per_mm=1600",
        "smoothie:acceleration=3000",
        "smoothie:uart0.baud_rate=115200",
    ] {
        assert!(out.lines().any(|l| l == line), "{line} in\n{out}");
    }
    assert_eq!(
        r.marc.ok(&["settings", "get", "smoothie:acceleration"]),
        "smoothie:acceleration=3000\n"
    );
    assert_ne!(r.marc.run(&["settings", "get", "smoothie:nothing"]).code, 0);
    assert!(
        r.dev.lines().iter().all(|l| l.starts_with("cat ")),
        "{:?}",
        r.dev.lines()
    );
    assert!(r.dev.sets().is_empty());
    assert!(r.backups().is_empty());
}

#[test]
fn s10b_c07_set_without_yes_shows_key_old_new_and_writes_nothing() {
    let mut r = rig(Kind::Smoothie);
    let out = r
        .marc
        .ok(&["settings", "set", "smoothie:alpha_steps_per_mm=81"]);
    let line = out
        .lines()
        .find(|l| l.contains("alpha_steps_per_mm"))
        .unwrap_or_else(|| panic!("no row in {out}"));
    assert!(line.contains("80") && line.contains("81"), "{line}");
    assert!(out.contains("--yes"), "{out}");
    assert!(
        !out.contains("@@"),
        "Smoothie is written per key, not as a file diff: {out}"
    );
    assert!(r.dev.sets().is_empty(), "a config-set before --yes");
    assert_eq!(r.dev.board(), SM_CONFIG);
    assert!(r.backups().is_empty(), "a backup before --yes");
}

#[test]
fn s10b_c07_set_with_yes_sends_one_config_set_keeps_the_backup_and_the_same_value_again_nothing() {
    let mut r = rig(Kind::Smoothie);
    let out = r.marc.ok(&[
        "settings",
        "set",
        "smoothie:alpha_steps_per_mm=81.5",
        "--yes",
    ]);
    assert!(out.contains("written"), "{out}");
    assert_eq!(r.dev.sets(), ["config-set sd alpha_steps_per_mm 81.5"]);
    assert_eq!(
        r.dev.board(),
        SM_CONFIG.replace("alpha_steps_per_mm 80   #", "alpha_steps_per_mm 81.5   #")
    );
    let baks = r.backups();
    assert_eq!(baks.len(), 1, "{baks:?}");
    assert_eq!(r.backup_bytes(&baks[0]), SM_CONFIG.as_bytes());
    // the same value again: nothing differs, exit 0, no second set, no second backup
    let out = r.marc.ok(&[
        "settings",
        "set",
        "smoothie:alpha_steps_per_mm=81.5",
        "--yes",
    ]);
    assert!(out.contains("Nothing changes"), "{out}");
    assert_eq!(r.dev.sets().len(), 1);
    assert_eq!(r.backups().len(), 1);
    // every line sent is a cat, a config-set with a number or a config-get
    for l in r.dev.lines() {
        assert!(
            l.starts_with("cat /sd/config")
                || l.starts_with("config-get sd ")
                || l.starts_with("config-set sd "),
            "{l}"
        );
        assert!(!l.to_lowercase().contains("reset"));
    }
}

#[test]
fn s10b_c07_hostile_values_and_keys_never_reach_the_board() {
    let mut r = rig(Kind::Smoothie);
    for bad in [
        "smoothie:alpha_steps_per_mm=1e3",
        "smoothie:alpha_steps_per_mm=NaN",
        "smoothie:alpha_steps_per_mm=inf",
        "smoothie:alpha_steps_per_mm=1,5",
        "smoothie:alpha_steps_per_mm=5\nreset",
        "smoothie:alpha_steps_per_mm=5 # c",
        "smoothie:alpha_steps_per_mm=5 6",
        "smoothie:alpha_steps_per_mm=5;M112",
        "smoothie:alpha_steps_per_mm=",
        "smoothie:alpha_steps_per_mm",
        "smoothie:alpha_steps_per_mm=+5",
        "smoothie:alpha_steps_per_mm=0x10",
        "smoothie:alpha_steps_per_mm reset=5",
        "smoothie:alpha_steps_per_mm\nreset=5",
        "smoothie:ALPHA_STEPS_PER_MM=5",
        // out of the catalogue's range
        "smoothie:alpha_steps_per_mm=0",
        "smoothie:alpha_steps_per_mm=-5",
        "smoothie:alpha_steps_per_mm=1000001",
        // not mapped: a pin, the baud rate, a key that is not there
        "smoothie:alpha_step_pin=5",
        "smoothie:uart0.baud_rate=9600",
        "smoothie:nothing_here=5",
    ] {
        let ran = r.marc.run(&["settings", "set", bad, "--yes"]);
        assert_ne!(ran.code, 0, "{bad:?}: {ran:?}");
        assert!(
            r.dev.sets().is_empty(),
            "{bad:?} reached the board: {:?}",
            r.dev.sets()
        );
        assert_eq!(r.dev.board(), SM_CONFIG, "{bad:?}");
    }
    // a key twice in one command
    assert_ne!(
        r.marc
            .run(&[
                "settings",
                "set",
                "smoothie:acceleration=1",
                "smoothie:acceleration=2",
                "--yes"
            ])
            .code,
        0
    );
    assert!(r.dev.sets().is_empty());
    assert!(r.backups().is_empty());
}

#[test]
fn s10b_c07_export_then_import_of_the_same_file_writes_nothing_and_an_edit_shows_one_key() {
    let mut r = rig(Kind::Smoothie);
    let target = r.files.path().join("export.txt");
    let t = target.display().to_string();
    r.marc.ok(&["settings", "export", "-f", &t]);
    assert_eq!(std::fs::read(&target).unwrap(), SM_CONFIG.as_bytes());
    for yes in [false, true] {
        let mut line = vec!["settings", "import", "-f", &t];
        if yes {
            line.push("--yes");
        }
        let out = r.marc.ok(&line);
        assert!(out.contains("Nothing changes"), "{out}");
    }
    assert!(
        r.marc
            .ok(&["settings", "diff", "-f", &t])
            .contains("Nothing changes")
    );
    assert!(r.dev.sets().is_empty());
    assert!(r.backups().is_empty());
    // one value edited in the export: exactly that key shows, the others do not
    let edited = r.file(
        "edited.txt",
        &SM_CONFIG.replace("acceleration 3000", "acceleration 3100"),
    );
    let out = r.marc.ok(&["settings", "diff", "-f", &edited, "--yes"]);
    assert!(
        out.contains("acceleration") && out.contains("3000") && out.contains("3100"),
        "{out}"
    );
    for other in [
        "alpha_steps_per_mm",
        "beta_steps_per_mm",
        "gamma_steps_per_mm",
        "default_feed_rate",
    ] {
        assert!(!out.contains(other), "{other} in {out}");
    }
    assert!(r.dev.sets().is_empty(), "diff wrote even with --yes");
    let out = r.marc.ok(&["settings", "import", "-f", &edited]);
    assert!(out.contains("3100") && r.dev.sets().is_empty(), "{out}");
    r.marc.ok(&["settings", "import", "-f", &edited, "--yes"]);
    assert_eq!(r.dev.sets(), ["config-set sd acceleration 3100"]);
    assert_eq!(
        r.dev.board(),
        SM_CONFIG.replace("acceleration 3000", "acceleration 3100")
    );
    assert_eq!(r.backups().len(), 1);
}

#[test]
fn s10b_c07_import_of_a_hostile_file_cannot_inject_a_command_a_comment_or_a_second_token() {
    let mut r = rig(Kind::Smoothie);
    let wanted = "alpha_steps_per_mm 90 # evil\nbeta_steps_per_mm 5 6\nacceleration 1e3\ngamma_steps_per_mm NaN\nreset\nM112\nalpha_step_pin 9\nuart0.baud_rate 1\ndefault_feed_rate 5000\nconfig-set sd acceleration 1\n";
    let w = r.file("evil.txt", wanted);
    let _ = r.marc.run(&["settings", "import", "-f", &w, "--yes"]);
    for set in r.dev.sets() {
        let words: Vec<&str> = set.split(' ').collect();
        assert_eq!(words.len(), 4, "{set}");
        assert!(
            words[3].parse::<f64>().is_ok()
                && words[3]
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-'),
            "{set}"
        );
        assert!(
            ["alpha_steps_per_mm", "default_feed_rate"].contains(&words[2]),
            "a key outside the plain numbers was written: {set}"
        );
    }
    let board = r.dev.board();
    assert!(
        !board.contains("evil") && !board.contains("reset") && !board.contains("M112"),
        "{board}"
    );
    assert_eq!(board.lines().count(), SM_CONFIG.lines().count(), "{board}");
    assert!(board.contains("beta_steps_per_mm  80\t# Y steps"));
    assert!(board.contains("alpha_step_pin 2.0^"));
    assert!(board.contains("uart0.baud_rate 115200"));
    for l in r.dev.lines() {
        assert!(!l.to_lowercase().contains("reset") && l != "M112", "{l}");
    }
}

// ---------------------------------------------------------------------------------------------
// Duet
// ---------------------------------------------------------------------------------------------

#[test]
fn s10c_c08_get_prints_rows_and_nothing_goes_to_the_duet() {
    let mut r = rig(Kind::Duet(DU_CONFIG));
    let out = r.marc.ok(&["settings", "get"]);
    for line in [
        "duet:M92.X=80",
        "duet:M92.Z=400",
        "duet:M203.Z=180",
        "duet:M201.Y=500",
        "duet:M208S1.Z=0",
        "duet:M208.X=300",
    ] {
        assert!(out.lines().any(|l| l == line), "{line} in\n{out}");
    }
    assert_eq!(
        r.marc.ok(&["settings", "get", "duet:M92.X"]),
        "duet:M92.X=80\n"
    );
    assert_ne!(r.marc.run(&["settings", "get", "duet:M92.Q"]).code, 0);
    assert!(r.dev.lines().is_empty(), "bytes went to the Duet");
    assert!(r.backups().is_empty());
    assert_eq!(r.duet_disk(), DU_CONFIG);
}

#[test]
fn s10c_c08_set_without_yes_shows_the_diff_of_config_g_and_writes_nothing() {
    let mut r = rig(Kind::Duet(DU_CONFIG));
    let out = r.marc.ok(&["settings", "set", "duet:M92.X=81"]);
    assert!(out.contains("-M92 X80 Y80 Z400 E420:420  ; steps"), "{out}");
    assert!(out.contains("+M92 X81 Y80 Z400 E420:420  ; steps"), "{out}");
    assert!(out.contains("config.g"), "the diff names the file: {out}");
    assert!(out.contains("--yes"), "{out}");
    assert_eq!(r.duet_disk(), DU_CONFIG, "no bytes before --yes");
    assert!(r.backups().is_empty(), "no backup before --yes");
    assert!(r.dev.lines().is_empty());
}

#[test]
fn s10c_c08_set_with_yes_replaces_only_that_parameter_keeps_the_backup_and_sends_nothing() {
    let mut r = rig(Kind::Duet(DU_CONFIG));
    let out = r.marc.ok(&[
        "settings",
        "set",
        "duet:M92.X=81",
        "duet:M208.Y=210",
        "--yes",
    ]);
    assert!(out.contains("written"), "{out}");
    assert_eq!(
        r.duet_disk(),
        DU_CONFIG
            .replace("M92 X80 ", "M92 X81 ")
            .replace("M208 X300 Y200", "M208 X300 Y210")
    );
    let baks = r.backups();
    assert_eq!(baks.len(), 1, "{baks:?}");
    assert_eq!(r.backup_bytes(&baks[0]), DU_CONFIG.as_bytes());
    let out = r.marc.ok(&["settings", "set", "duet:M92.X=81", "--yes"]);
    assert!(out.contains("Nothing changes"), "{out}");
    assert_eq!(r.backups().len(), 1);
    assert!(r.dev.lines().is_empty(), "a write sent bytes to the Duet");
    assert!(!std::fs::read_dir(r.files.path()).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".curvyo-tmp")
    }));
}

#[test]
fn s10c_c08_hostile_values_and_held_lines_never_reach_config_g() {
    let mut r = rig(Kind::Duet(DU_CONFIG));
    for bad in [
        "duet:M92.X=1e3",
        "duet:M92.X=NaN",
        "duet:M92.X=inf",
        "duet:M92.X=1,5",
        "duet:M92.X=5\nM999",
        "duet:M92.X=5 ; evil",
        "duet:M92.X=5 Y9",
        "duet:M92.X=5;",
        "duet:M92.X={1+1}",
        "duet:M92.X=\"5\"",
        "duet:M92.X=5:5",
        "duet:M92.X=",
        "duet:M92.X",
        "duet:M92.X=0",
        "duet:M92.X=-3",
        "duet:M203.Y=1000001",
        "duet:M208.X=-100001",
        "duet:m92.x=5",
        "duet:M92.E=5",
        "duet:M92 X=5",
        "duet:M92.X\nM999=5",
    ] {
        let ran = r.marc.run(&["settings", "set", bad, "--yes"]);
        assert_ne!(ran.code, 0, "{bad:?}: {ran:?}");
        assert_eq!(r.duet_disk(), DU_CONFIG, "{bad:?}");
    }
    assert!(r.backups().is_empty());
    assert!(r.dev.lines().is_empty());
}

#[test]
fn s10c_c08_a_repeated_code_a_checksum_line_or_a_block_is_not_written_by_set() {
    for text in [
        "M92 X80 Y80\nM92 X90\n",
        "N10 M92 X80 Y80*71\n",
        "if true\n  M92 X80\n",
        "M92 X{move.axes[0].max}\n",
    ] {
        let mut r = rig(Kind::Duet(Box::leak(text.to_owned().into_boxed_str())));
        let ran = r.marc.run(&["settings", "set", "duet:M92.X=81", "--yes"]);
        assert_ne!(ran.code, 0, "{text:?}: {ran:?}");
        assert_eq!(r.duet_disk(), text, "{text:?}");
        assert!(r.backups().is_empty(), "{text:?}");
    }
}

#[test]
fn s10c_c08_export_then_import_of_the_same_file_writes_nothing_and_an_edit_shows_one_line() {
    let mut r = rig(Kind::Duet(DU_CONFIG));
    let target = r.files.path().join("export.g");
    let t = target.display().to_string();
    r.marc.ok(&["settings", "export", "-f", &t]);
    assert_eq!(std::fs::read(&target).unwrap(), DU_CONFIG.as_bytes());
    for yes in [false, true] {
        let mut line = vec!["settings", "import", "-f", &t];
        if yes {
            line.push("--yes");
        }
        let out = r.marc.ok(&line);
        assert!(out.contains("Nothing changes"), "{out}");
    }
    assert!(
        r.marc
            .ok(&["settings", "diff", "-f", &t])
            .contains("Nothing changes")
    );
    assert_eq!(r.duet_disk(), DU_CONFIG);
    assert!(r.backups().is_empty());
    // an edited export: exactly that line is in the diff
    let edited = r.file("edited.g", &DU_CONFIG.replace("M203 X6000", "M203 X7000"));
    let out = r.marc.ok(&["settings", "diff", "-f", &edited, "--yes"]);
    let changed: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with('-') || l.starts_with('+'))
        .collect();
    assert!(
        changed.iter().any(|l| l.starts_with("-M203 X6000")),
        "{out}"
    );
    assert!(
        changed.iter().any(|l| l.starts_with("+M203 X7000")),
        "{out}"
    );
    assert_eq!(
        changed
            .iter()
            .filter(|l| !l.starts_with("---") && !l.starts_with("+++"))
            .count(),
        2,
        "{out}"
    );
    assert_eq!(r.duet_disk(), DU_CONFIG, "diff wrote even with --yes");
    r.marc.ok(&["settings", "import", "-f", &edited, "--yes"]);
    assert_eq!(r.duet_disk(), DU_CONFIG.replace("M203 X6000", "M203 X7000"));
    assert_eq!(r.backups().len(), 1);
    assert!(r.dev.lines().is_empty());
}

#[test]
fn s10c_c08_import_of_a_hostile_file_cannot_inject_a_parameter_a_code_or_a_comment() {
    let mut r = rig(Kind::Duet(DU_CONFIG));
    let wanted = "M92 X81 ; evil\nM92 Y{1+1} Z5:5\nM203 X1e3 Y6001 Z180\nM999\nM201 X500 Y500 Z25\nM208 X0 Y0 Z\"1\" S1\nM550 P\"x\"\n";
    let w = r.file("evil.g", wanted);
    let _ = r.marc.run(&["settings", "import", "-f", &w, "--yes"]);
    let disk = r.duet_disk();
    assert!(
        !disk.contains("evil") && !disk.contains("M999") && !disk.contains("{1+1}"),
        "{disk}"
    );
    assert_eq!(disk.lines().count(), DU_CONFIG.lines().count(), "{disk}");
    assert!(disk.contains("M550 P\"a;b\"  ; name"), "{disk}");
    assert!(disk.contains("E420:420"), "{disk}");
    assert!(!disk.contains("1e3"), "{disk}");
    // only plain numbers of mapped keys can differ: the lines that changed are known ones
    for (a, b) in DU_CONFIG.lines().zip(disk.lines()) {
        if a != b {
            assert!(
                b.starts_with("M92 ") || b.starts_with("M203 ") || b.starts_with("M201 "),
                "{a:?} -> {b:?}"
            );
        }
    }
    assert!(r.dev.lines().is_empty());
}
