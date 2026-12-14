//! `specs/3q0n` slice 6, S6-C9 (nightly): the same hook program on a real Linux input device. A
//! virtual dial is made through `/dev/uinput` by `scripts/uinput_replay.py` (Python standard
//! library; no Rust `unsafe`, no new dependency), the hook finds it by scanning
//! `/sys/class/input` like on the machine, and the script's events and its end (the device is
//! destroyed: the unplug) drive the same checks as the FIFO test. Only the nightly run has
//! `/dev/uinput`; where it is not writable the test says so and passes (the brief's choice; ADR
//! 2sak says fail, and the nightly job opens the device first so a skip there shows in its log).
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::{Child, Command};
use std::time::Instant;

use curvyo_connector_core::ClientKind;

use super::input_hook::{WAIT, armed, armed_after, open, poll, rig_with};

/// Ends the script's process even when the test fails.
struct Replay(Child);

impl Drop for Replay {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn skip(why: &str) {
    eprintln!("SKIPPED s6_c09 (nightly uinput test): {why}");
}

fn script_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/uinput_replay.py")
}

#[test]
fn s6_c09_nightly_a_virtual_dial_on_uinput_jogs_and_unplugging_cancels() {
    if std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .is_err()
    {
        return skip(
            "/dev/uinput is not writable (sudo modprobe uinput; sudo chmod 666 /dev/uinput)",
        );
    }
    let tmp = tempfile::tempdir().unwrap();
    let go = |n: u8| tmp.path().join(format!("go{n}"));
    let script = tmp.path().join("events");
    std::fs::write(
        &script,
        format!(
            "wait-file {}\nrepeat-until {} rel 7 1\nwait-file {}\nrepeat-until {} abs 0x10 1\nwait-file {}\nend\n",
            go(1).display(),
            go(4).display(),
            go(2).display(),
            go(5).display(),
            go(3).display()
        ),
    )
    .unwrap();
    let ready = tmp.path().join("ready");
    let child = Command::new("python3")
        .arg("-I")
        .arg(script_path())
        .arg(&ready)
        .arg(&script)
        .spawn();
    let Ok(child) = child else {
        return skip("python3 is not installed");
    };
    let mut replay = Replay(child);
    let until = Instant::now() + WAIT;
    while !ready.exists() {
        if let Some(status) = replay.0.try_wait().unwrap() {
            return skip(&format!("the script made no device ({status})"));
        }
        assert!(Instant::now() < until, "the virtual dial never appeared");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let node = std::fs::read_to_string(&ready).unwrap();
    if std::fs::File::open(node.trim()).is_err() {
        return skip(&format!("{} is not readable by this user", node.trim()));
    }

    let rig = rig_with(false);
    let mut ctl = open(&rig, ClientKind::Ctl);
    assert!(armed_after(&mut ctl));
    // The dial's tick: one step on X once the hook knows it is armed (the script repeats the
    // tick until the head moved; a tick before the hook knew is dropped).
    std::fs::write(go(1), "").unwrap();
    poll("the dial tick moved the head", || {
        rig.machine.text().contains("X1.000 ")
    });
    std::fs::write(go(4), "").unwrap();
    // The D-pad held, then the device is destroyed: the jog is cancelled with 0x85 and the arm
    // is gone.
    let before = rig.machine.bytes().len();
    std::fs::write(go(2), "").unwrap();
    poll("a held jog started", || {
        rig.machine
            .text()
            .get(before..)
            .is_some_and(|s| s.contains("$J=G91 G21 X"))
    });
    std::fs::write(go(5), "").unwrap();
    std::fs::write(go(3), "").unwrap();
    poll("the unplug cancelled the jog", || {
        rig.machine.bytes()[before..].contains(&0x85)
    });
    poll("the arm is gone", || !armed(&mut ctl));
}
