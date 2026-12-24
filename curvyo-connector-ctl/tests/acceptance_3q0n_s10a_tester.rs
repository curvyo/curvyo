//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 10a (S10a-C10) for
//! `curvyoctl settings get|set|export|import|diff` on a `LinuxCNC` machine whose INI lives on the
//! connector's host: the diff before a write, nothing written without `--yes`, export then import
//! of the same file writes nothing, hostile values. A `linuxcncrsh` double records the link.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::assert_is_empty
)]

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod common;

use common::{Computer, Connector, WAIT, computer, connector};

const SAMPLE: &str = "# machine\n[TRAJ]\nCOORDINATES = X Y Z\nMAX_LINEAR_VELOCITY = 50\n\n[JOINT_0]\nMAX_VELOCITY = 30.0   \nMAX_ACCELERATION=200\nMIN_LIMIT = -1\nMAX_LIMIT = 300\nSCALE = 400\n; end\n[AXIS_X]\nMAX_VELOCITY = 30\n";

struct Rsh {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Rsh {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, s) = (Arc::clone(&received), Arc::clone(&stop));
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
                let mut buf = [0_u8; 512];
                while !s.load(Ordering::Relaxed) {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            rec.lock().unwrap().extend_from_slice(&buf[..n]);
                            // An idle machine that is off, so the write gate sees its state.
                            let said = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                            if said.contains("get machine") {
                                let _ = stream.write_all(b"MACHINE OFF\r\n");
                            }
                            if said.contains("get program_status") {
                                let _ = stream.write_all(b"PROGRAM_STATUS IDLE\r\n");
                            }
                        }
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
        });
        Self {
            port,
            received,
            stop,
            thread: Some(thread),
        }
    }

    /// What the link got besides hello, enable and the `get` polls.
    fn others(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.received.lock().unwrap())
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| {
                !l.is_empty()
                    && !l.starts_with("get ")
                    && l != "hello EMC curvyo 1.0"
                    && l != "set enable EMCTOO"
                    && l != "set verbose on"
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
    marc: Computer,
    connector: Connector,
    rsh: Rsh,
    ini: PathBuf,
    conf: tempfile::TempDir,
}

fn rig() -> Rig {
    let rsh = Rsh::start();
    let connector = connector();
    let mut marc = computer("marc-laptop");
    let conf = tempfile::tempdir().unwrap();
    let ini = conf.path().join("mill.ini");
    std::fs::write(&ini, SAMPLE).unwrap();
    std::fs::write(
        &marc.config,
        format!(
            "format = 8\nname = \"workshop-mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"linuxcnc-rsh\"\nport = {}\nini = \"{}\"\n",
            rsh.port,
            ini.display()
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
    std::thread::sleep(Duration::from_millis(500));
    Rig {
        marc,
        connector,
        rsh,
        ini,
        conf,
    }
}

impl Rig {
    fn disk(&self) -> String {
        std::fs::read_to_string(&self.ini).unwrap()
    }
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
    fn file(&self, name: &str, text: &str) -> String {
        let p = self.conf.path().join(name);
        std::fs::write(&p, text).unwrap();
        p.display().to_string()
    }
}

#[test]
fn s10a_c10_get_prints_ini_rows_and_writes_nothing() {
    let mut r = rig();
    let out = r.marc.ok(&["settings", "get"]);
    for line in [
        "ini:AXIS_X.MAX_VELOCITY=30",
        "ini:JOINT_0.MAX_VELOCITY=30.0",
        "ini:JOINT_0.SCALE=400",
        "ini:TRAJ.COORDINATES=X Y Z",
    ] {
        assert!(out.lines().any(|l| l == line), "{line} in\n{out}");
    }
    let one = r.marc.ok(&["settings", "get", "ini:AXIS_X.MAX_VELOCITY"]);
    assert_eq!(one, "ini:AXIS_X.MAX_VELOCITY=30\n");
    let ran = r.marc.run(&["settings", "get", "ini:AXIS_X.NOPE"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert_eq!(r.disk(), SAMPLE);
    assert!(r.backups().is_empty());
    assert!(r.rsh.others().is_empty());
}

#[test]
fn s10a_c10_set_without_yes_prints_the_diff_and_writes_nothing() {
    let mut r = rig();
    let out = r
        .marc
        .ok(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=31"]);
    assert!(out.contains("-MAX_VELOCITY = 30\n"), "{out}");
    assert!(out.contains("+MAX_VELOCITY = 31\n"), "{out}");
    assert!(out.contains("mill.ini"), "the diff names the file: {out}");
    assert!(out.contains("--yes"), "says how to write it: {out}");
    assert_eq!(r.disk(), SAMPLE, "no bytes before --yes");
    assert!(r.backups().is_empty(), "no backup before --yes");
}

#[test]
fn s10a_c10_set_with_yes_shows_the_diff_writes_one_value_and_keeps_a_backup() {
    let mut r = rig();
    let out = r
        .marc
        .ok(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=31", "--yes"]);
    assert!(out.contains("+MAX_VELOCITY = 31\n"), "{out}");
    assert!(out.contains("ini:AXIS_X.MAX_VELOCITY"), "{out}");
    assert!(out.contains("written"), "{out}");
    assert_eq!(
        r.disk(),
        SAMPLE.replace(
            "[AXIS_X]\nMAX_VELOCITY = 30\n",
            "[AXIS_X]\nMAX_VELOCITY = 31\n"
        )
    );
    let baks = r.backups();
    assert_eq!(baks.len(), 1, "{baks:?}");
    let bak = r
        .connector
        .dir
        .path()
        .join("backups")
        .join("workshop-mill")
        .join(&baks[0]);
    assert_eq!(std::fs::read_to_string(bak).unwrap(), SAMPLE);
    // The same again: nothing differs, nothing is written, exit 0, still one backup.
    let before = r.disk();
    let out = r
        .marc
        .ok(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=31", "--yes"]);
    assert!(out.contains("Nothing changes"), "{out}");
    assert_eq!(r.disk(), before);
    assert_eq!(r.backups().len(), 1);
    assert!(r.rsh.others().is_empty());
}

#[test]
fn s10a_c10_hostile_values_never_reach_the_file() {
    let mut r = rig();
    for bad in [
        "ini:AXIS_X.MAX_VELOCITY=1e3",
        "ini:AXIS_X.MAX_VELOCITY=NaN",
        "ini:AXIS_X.MAX_VELOCITY=inf",
        "ini:AXIS_X.MAX_VELOCITY=1,5",
        "ini:AXIS_X.MAX_VELOCITY=5\n[X]\nA=1",
        "ini:AXIS_X.MAX_VELOCITY=5 # c",
        "ini:AXIS_X.MAX_VELOCITY=5;",
        "ini:AXIS_X.MAX_VELOCITY=",
        "ini:AXIS_X.MAX_VELOCITY",
        "ini:AXIS_X.MAX_VELOCITY=+5",
        "ini:AXIS_X.MAX_VELOCITY=0x10",
        "ini:axis_x.max_velocity=5",
        "ini:AXIS_X.MAX_VELOCITY=1=2",
    ] {
        let ran = r.marc.run(&["settings", "set", bad, "--yes"]);
        assert_ne!(ran.code, 0, "{bad:?}: {ran:?}");
        assert_eq!(r.disk(), SAMPLE, "{bad:?}");
    }
    // out of the catalogue's range, with --yes: refused, nothing written
    for bad in [
        "ini:AXIS_X.MAX_VELOCITY=-5",
        "ini:AXIS_X.MAX_VELOCITY=0",
        "ini:AXIS_X.MAX_VELOCITY=1000001",
    ] {
        let ran = r.marc.run(&["settings", "set", bad, "--yes"]);
        assert_ne!(ran.code, 0, "{bad}: {ran:?}");
        assert_eq!(r.disk(), SAMPLE, "{bad}");
    }
    assert!(r.backups().is_empty());
    // a key twice in one command, a key the file lacks
    assert_ne!(
        r.marc
            .run(&[
                "settings",
                "set",
                "ini:AXIS_X.MAX_VELOCITY=1",
                "ini:AXIS_X.MAX_VELOCITY=2",
                "--yes"
            ])
            .code,
        0
    );
    assert_ne!(
        r.marc
            .run(&["settings", "set", "ini:AXIS_Y.MAX_VELOCITY=1", "--yes"])
            .code,
        0
    );
    assert_eq!(r.disk(), SAMPLE);
}

#[test]
fn s10a_c10_export_then_import_of_the_same_file_writes_nothing() {
    let mut r = rig();
    let target = r.conf.path().join("export.ini");
    let t = target.display().to_string();
    r.marc.ok(&["settings", "export", "-f", &t]);
    assert_eq!(
        std::fs::read(&target).unwrap(),
        SAMPLE.as_bytes(),
        "export is the INI text itself"
    );
    for yes in [false, true] {
        let mut line = vec!["settings", "import", "-f", &t];
        if yes {
            line.push("--yes");
        }
        let out = r.marc.ok(&line);
        assert!(out.contains("Nothing changes"), "{out}");
        assert_eq!(r.disk(), SAMPLE);
        assert!(
            r.backups().is_empty(),
            "import of the same file made a backup"
        );
    }
    let out = r.marc.ok(&["settings", "diff", "-f", &t]);
    assert!(out.contains("Nothing changes"), "{out}");
    assert!(r.rsh.others().is_empty());
}

#[test]
fn s10a_c10_diff_shows_the_changes_and_never_writes_import_writes_only_with_yes() {
    let mut r = rig();
    let wanted = SAMPLE
        .replace("[AXIS_X]\nMAX_VELOCITY = 30", "[AXIS_X]\nMAX_VELOCITY = 44")
        .replace("COORDINATES = X Y Z", "COORDINATES = X Y")
        .replace("SCALE = 400", "SCALE = 800");
    let w = r.file("wanted.ini", &wanted);
    let out = r.marc.ok(&["settings", "diff", "-f", &w, "--yes"]);
    assert!(out.contains("+MAX_VELOCITY = 44"), "{out}");
    assert!(out.contains("+SCALE = 800"), "{out}");
    assert!(
        !out.contains("+COORDINATES"),
        "a text key is never changed: {out}"
    );
    assert!(
        out.contains("COORDINATES"),
        "the skipped text key is named: {out}"
    );
    assert_eq!(r.disk(), SAMPLE, "diff never writes, even with --yes");
    assert!(r.backups().is_empty());
    // import without --yes: the same diff, no write
    let out = r.marc.ok(&["settings", "import", "-f", &w]);
    assert!(out.contains("+MAX_VELOCITY = 44"), "{out}");
    assert_eq!(r.disk(), SAMPLE);
    // import with --yes writes the two numeric keys only; the text key is reported as not changed,
    // so the run exits non-zero for what was skipped, but every other byte is as it was
    let ran = r.marc.run(&["settings", "import", "-f", &w, "--yes"]);
    let want = SAMPLE
        .replace("[AXIS_X]\nMAX_VELOCITY = 30", "[AXIS_X]\nMAX_VELOCITY = 44")
        .replace("SCALE = 400", "SCALE = 800");
    assert_eq!(r.disk(), want, "{ran:?}");
    assert_eq!(r.backups().len(), 1);
    assert!(r.rsh.others().is_empty());
}

#[test]
fn s10a_c10_import_of_a_hostile_file_cannot_inject_lines_or_sections() {
    let mut r = rig();
    // A wanted file whose values carry comments, an include and another section: only numeric
    // mapped keys with plain numbers are taken.
    let wanted = "[AXIS_X]\nMAX_VELOCITY = 44 # evil\nMAX_ACCELERATION = 1e3\n[EVIL]\nX = 1\n#INCLUDE /etc/passwd\n[JOINT_0]\nSCALE = 5\\\n6\nMIN_LIMIT = NaN\n";
    let w = r.file("evil.ini", wanted);
    let ran = r.marc.run(&["settings", "import", "-f", &w, "--yes"]);
    let disk = r.disk();
    assert!(!disk.contains("EVIL"), "{ran:?}\n{disk}");
    assert!(!disk.contains("passwd"), "{disk}");
    assert!(
        !disk.contains('#') || disk.matches('#').count() == SAMPLE.matches('#').count(),
        "{disk}"
    );
    assert_eq!(disk.lines().count(), SAMPLE.lines().count(), "{disk}");
    for line in disk.lines() {
        assert!(
            SAMPLE.lines().any(|s| s == line)
                || line.starts_with("MAX_VELOCITY = ")
                || line.starts_with("SCALE = ")
                || line.starts_with("MIN_LIMIT = ")
                || line.starts_with("MAX_ACCELERATION"),
            "{line}"
        );
    }
    assert!(!disk.contains("NaN") && !disk.contains("1e3"), "{disk}");
}

/// FINDING (same root as the connector test): `curvyoctl settings set` on a text key shows a diff
/// and with `--yes` the connector writes a number over `COORDINATES = X Y Z`.
#[test]
fn s10a_c10_set_on_a_text_key_is_refused() {
    let mut r = rig();
    let ran = r
        .marc
        .run(&["settings", "set", "ini:TRAJ.COORDINATES=5", "--yes"]);
    assert_eq!(r.disk(), SAMPLE, "{ran:?}");
}

/// FINDING (low): the diff is a text compare, the connector's "unchanged" a numeric one, so `31`
/// to `31.0` shows a change in the diff and then reports "unchanged" and writes nothing.
#[test]
fn s10a_c10_a_diff_is_shown_only_for_what_will_be_written() {
    let mut r = rig();
    let out = r
        .marc
        .ok(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=30.0", "--yes"]);
    assert!(
        !out.contains("+MAX_VELOCITY") || r.disk() != SAMPLE,
        "a diff was shown but nothing was written: {out}"
    );
}
