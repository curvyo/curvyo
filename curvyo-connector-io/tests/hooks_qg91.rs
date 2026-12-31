//! `specs/qg91-machine-heads` slice 4, the hooks themselves (ADR gy9m R2, R3, R9, R10): the
//! ownership verdict as a table and on real files (criterion 46), the exact environment and the
//! call without arguments (48), exit codes, the time limit and a chatty hook (51), the shipped
//! `pwm-sysfs` hook against a stand-in sysfs folder (56). No root is needed: `--hooks-dir` lets
//! the state directory's owner own hooks.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

use curvyo_connector_core::addon::{AddonConfig, HookCause, HookEvent, environment};
use curvyo_connector_core::{MachineId, Uuid};
use curvyo_connector_io::hooks::pwm_sysfs::{BAD_INPUT, run};
use curvyo_connector_io::hooks::{
    FileFacts, FileKind, HookFolders, HooksDirError, MAX_OUTPUT, Unusable, call, command, verdict,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/hooks")
        .join(name)
}

/// A fresh hooks folder with the fixture hooks at mode 0755 (a CI umask of 002 would leave them
/// group-writable).
pub fn hooks_dir(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in names {
        let to = dir.path().join(name);
        // `slow` is the fixture that ends with its folder: a call cut short by the end of the test
        // leaves no process behind.
        let from = if *name == "slow" {
            "slow_ends_with_folder"
        } else {
            name
        };
        std::fs::copy(fixture(from), &to).unwrap();
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn machine() -> MachineId {
    MachineId::new(Uuid::from_u128(7))
}

fn addon(args: Vec<u64>) -> AddonConfig {
    AddonConfig {
        id: "air".to_owned(),
        kind: "air-pump".to_owned(),
        flow: true,
        hook: "record".to_owned(),
        args,
    }
}

/// Criterion 46: owner, write bits and kind, as a table over root, the connector's own user and
/// another user.
#[test]
fn c46_the_verdict_table() {
    let own = 1000;
    let file = |uid, mode| FileFacts {
        uid,
        mode,
        kind: FileKind::File,
    };
    let dir = |uid, mode| FileFacts {
        uid,
        mode,
        kind: FileKind::Dir,
    };
    let system = [0];
    let tests = [0, own];
    let table = [
        (file(0, 0o755), &system[..], true, Ok(())),
        (
            file(own, 0o755),
            &system[..],
            true,
            Err(Unusable::NotRootOwned),
        ),
        (file(own, 0o755), &tests[..], true, Ok(())),
        (
            file(4242, 0o755),
            &tests[..],
            true,
            Err(Unusable::NotRootOwned),
        ),
        (file(0, 0o775), &system[..], true, Err(Unusable::Writable)),
        (file(0, 0o757), &system[..], true, Err(Unusable::Writable)),
        (
            file(0, 0o644),
            &system[..],
            true,
            Err(Unusable::NotExecutable),
        ),
        (
            dir(0, 0o755),
            &system[..],
            true,
            Err(Unusable::NotExecutable),
        ),
        (dir(0, 0o755), &system[..], false, Ok(())),
        (dir(0, 0o777), &system[..], false, Err(Unusable::Writable)),
        (
            FileFacts {
                uid: 0,
                mode: 0o755,
                kind: FileKind::Other,
            },
            &system[..],
            true,
            Err(Unusable::NotExecutable),
        ),
    ];
    for (facts, owners, hook, expected) in table {
        assert_eq!(
            verdict(facts, owners, hook),
            expected,
            "{facts:?} {owners:?}"
        );
    }
    assert_eq!(Unusable::NotRootOwned.cause(), "not-root-owned");
}

/// Criterion 46: on real files under `--hooks-dir`: a safe hook resolves, a group- or
/// world-writable one, a non-executable one, a symlink to a writable file and a missing one are
/// refused; the folder may not lie in the state directory; the default folders allow root only.
#[test]
fn c46_hooks_dir_files_and_the_state_directory() {
    let state = tempfile::tempdir().unwrap();
    let hooks = hooks_dir(&["record", "fail"]);
    let folders = HookFolders::only(hooks.path(), state.path()).unwrap();
    let record = folders.resolve("record").unwrap();
    assert_eq!(record, hooks.path().join("record").canonicalize().unwrap());
    assert_eq!(folders.resolve("nothing"), Err(Unusable::Missing));
    chmod(&hooks.path().join("fail"), 0o775);
    assert_eq!(folders.resolve("fail"), Err(Unusable::Writable));
    chmod(&hooks.path().join("fail"), 0o757);
    assert_eq!(folders.resolve("fail"), Err(Unusable::Writable));
    chmod(&hooks.path().join("fail"), 0o644);
    assert_eq!(folders.resolve("fail"), Err(Unusable::NotExecutable));
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("target");
    std::fs::copy(fixture("record"), &target).unwrap();
    chmod(&target, 0o777);
    symlink(&target, hooks.path().join("linked")).unwrap();
    assert_eq!(folders.resolve("linked"), Err(Unusable::Writable));
    chmod(&target, 0o755);
    assert!(folders.resolve("linked").is_ok(), "the target is checked");

    let inside = state.path().join("hooks");
    std::fs::create_dir(&inside).unwrap();
    assert!(matches!(
        HookFolders::only(&inside, state.path()),
        Err(HooksDirError::InStateDir(_))
    ));
    assert!(matches!(
        HookFolders::only(state.path(), state.path()),
        Err(HooksDirError::InStateDir(_))
    ));
    let mine = std::fs::metadata(hooks.path().join("record"))
        .unwrap()
        .uid();
    if mine != 0 {
        // The default folders allow root only: the same file owned by the test user is refused.
        let facts = FileFacts {
            uid: mine,
            mode: 0o755,
            kind: FileKind::File,
        };
        assert_eq!(verdict(facts, &[0], true), Err(Unusable::NotRootOwned));
    }
}

/// ADR gy9m R1 and R2 (architect review): a name that is a path never resolves, even past the
/// configuration check; a link into a writable subfolder of the hooks folder is refused.
#[test]
fn c46_path_names_and_a_writable_subfolder_are_refused() {
    let state = tempfile::tempdir().unwrap();
    let hooks = hooks_dir(&["record"]);
    let folders = HookFolders::only(hooks.path(), state.path()).unwrap();
    for name in ["/bin/sh", "../x", "../record", "sub/record"] {
        assert_eq!(folders.resolve(name), Err(Unusable::Missing), "{name}");
    }
    let sub = hooks.path().join("sub/deeper");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::copy(fixture("record"), sub.join("record")).unwrap();
    chmod(&sub.join("record"), 0o755);
    chmod(&sub, 0o755);
    chmod(&hooks.path().join("sub"), 0o755);
    symlink(sub.join("record"), hooks.path().join("linked")).unwrap();
    assert!(folders.resolve("linked").is_ok());
    chmod(&hooks.path().join("sub"), 0o777);
    assert_eq!(folders.resolve("linked"), Err(Unusable::Writable));
    chmod(&hooks.path().join("sub"), 0o755);
    chmod(&sub, 0o777);
    assert_eq!(folders.resolve("linked"), Err(Unusable::Writable));
}

/// Criterion 48: no arguments, the cleared environment holds exactly the seven variables (the
/// `record` fixture writes what it got), working directory `/`.
#[test]
fn c48_a_hook_gets_exactly_its_environment_and_no_arguments() {
    let hooks = hooks_dir(&["record"]);
    let path = hooks.path().join("record");
    let env = environment(HookEvent::Set(40), &addon(vec![0, 0, 40_000]), machine());
    assert_eq!(command(&path, &env).get_args().count(), 0);
    assert_eq!(command(&path, &env).get_current_dir(), Some(Path::new("/")));
    let outcome = call(&path, &env, Duration::from_secs(5));
    assert_eq!(outcome.result, Ok(()));
    let recorded = std::fs::read_to_string(hooks.path().join("record.out")).unwrap();
    assert_eq!(
        recorded,
        "CURVYO_ADDON=air\nCURVYO_ARGS=0 0 40000\nCURVYO_EVENT=set\nCURVYO_HOOK_PROTOCOL=1\n\
         CURVYO_MACHINE=00000000-0000-0000-0000-000000000007\nCURVYO_VALUE=40\nPATH=/usr/bin:/bin\n--\n"
    );
}

/// Criterion 51: a non-zero exit fails with its code, a hook still running at the limit is
/// killed and fails as timed out, and 1 MiB of output never blocks the call (4 KiB kept).
#[test]
fn c51_exit_codes_the_limit_and_a_chatty_hook() {
    let hooks = hooks_dir(&["fail", "slow", "noisy"]);
    let env = environment(HookEvent::Start, &addon(Vec::new()), machine());
    let failed = call(&hooks.path().join("fail"), &env, Duration::from_secs(5));
    assert_eq!(failed.result, Err(HookCause::Exit(Some(3))));
    assert_eq!(failed.output, "pump not found\n");
    let slow = call(&hooks.path().join("slow"), &env, Duration::from_millis(300));
    assert_eq!(slow.result, Err(HookCause::TimedOut));
    std::fs::write(hooks.path().join("go"), "").unwrap();
    let noisy = call(&hooks.path().join("noisy"), &env, Duration::from_secs(5));
    assert_eq!(noisy.result, Ok(()));
    assert_eq!(noisy.output.len(), MAX_OUTPUT);
}

/// A hook that is killed at the limit takes what it started with it, and the child is reaped.
#[test]
fn c51_a_hook_killed_at_the_limit_leaves_no_process_behind() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("spawns");
    let pidfile = dir.path().join("pid");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nsleep 300 &\necho $! > {}\nwait\n",
            pidfile.display()
        ),
    )
    .unwrap();
    chmod(&script, 0o755);
    let env = environment(HookEvent::Start, &addon(Vec::new()), machine());
    let started = std::time::Instant::now();
    let outcome = call(&script, &env, Duration::from_millis(500));
    assert_eq!(outcome.result, Err(HookCause::TimedOut));
    let pid = std::fs::read_to_string(&pidfile).unwrap().trim().to_owned();
    // The sleeper is killed with its group. Reaping the orphan is the system's own business:
    // where nothing reaps it (a container without an init, as on the CI runner) it stays a zombie,
    // which runs nothing. So "gone" is no `/proc` entry or the state `Z`; wait with a deadline.
    let runs = || {
        std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
            // `pid (comm) state …`: the state is the first word after the last `)`.
            stat.rsplit(')')
                .next()
                .and_then(|rest| rest.split_whitespace().next())
                != Some("Z")
        })
    };
    while runs() && started.elapsed() < Duration::from_secs(10) {
        std::thread::yield_now();
    }
    assert!(!runs(), "the sleeper {pid} outlived its hook");
}

fn vars(event: &str, value: Option<&str>, args: &str) -> Vec<(String, String)> {
    let mut vars = vec![
        ("CURVYO_EVENT".to_owned(), event.to_owned()),
        ("CURVYO_ARGS".to_owned(), args.to_owned()),
    ];
    if let Some(value) = value {
        vars.push(("CURVYO_VALUE".to_owned(), value.to_owned()));
    }
    vars
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Criterion 56: `pwm-sysfs` against a stand-in for `/sys/class/pwm`: `set` writes the period
/// and duty = period x v / 100 and enables for v above 0, `end` writes duty 0 and disables,
/// `start` exports a missing channel; bad variables exit 2, a failed write 3.
#[test]
fn c56_pwm_sysfs_writes_period_duty_and_enable() {
    let root = tempfile::tempdir().unwrap();
    let pwm = root.path().join("pwmchip0/pwm1");
    std::fs::create_dir_all(&pwm).unwrap();
    let args = "0 1 40000";
    run(root.path(), &vars("start", None, args)).unwrap();
    run(root.path(), &vars("set", Some("40"), args)).unwrap();
    assert_eq!(read(&pwm.join("period")), "40000");
    assert_eq!(read(&pwm.join("duty_cycle")), "16000");
    assert_eq!(read(&pwm.join("enable")), "1");
    run(root.path(), &vars("set", Some("0"), args)).unwrap();
    assert_eq!(read(&pwm.join("enable")), "0");
    run(root.path(), &vars("set", Some("80"), args)).unwrap();
    run(root.path(), &vars("end", Some("done"), args)).unwrap();
    assert_eq!(read(&pwm.join("duty_cycle")), "0");
    assert_eq!(read(&pwm.join("enable")), "0");
    for bad in [
        vars("set", Some("101"), args),
        vars("set", None, args),
        vars("set", Some("40"), "0 1"),
        vars("jump", None, args),
    ] {
        assert_eq!(run(root.path(), &bad).unwrap_err().0, BAD_INPUT, "{bad:?}");
    }
    let missing = tempfile::tempdir().unwrap();
    std::fs::create_dir(missing.path().join("pwmchip0")).unwrap();
    let error = run(missing.path(), &vars("set", Some("40"), args)).unwrap_err();
    assert_eq!(error.0, 3);
}
