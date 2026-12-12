//! ADR gy9m R9 end to end: the shipped `curvyo-hook-pwm-sysfs` binary, given a stand-in sysfs
//! root as its argument and the hook variables in a cleared environment, writes the channel and
//! maps bad variables to exit 2 and a failed write to exit 3 with the reason on stderr.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::{Command, Output};

const HOOK: &str = env!("CARGO_BIN_EXE_curvyo-hook-pwm-sysfs");

fn hook(root: &Path, vars: &[(&str, &str)]) -> Output {
    Command::new(HOOK)
        .arg(root)
        .env_clear()
        .envs(vars.iter().copied())
        .output()
        .unwrap()
}

#[test]
fn r9_the_shipped_hook_writes_sysfs_and_maps_exit_codes() {
    let root = tempfile::tempdir().unwrap();
    let pwm = root.path().join("pwmchip0/pwm1");
    std::fs::create_dir_all(&pwm).unwrap();
    let set = [
        ("CURVYO_EVENT", "set"),
        ("CURVYO_VALUE", "40"),
        ("CURVYO_ARGS", "0 1 40000"),
    ];
    let done = hook(root.path(), &set);
    assert_eq!(done.status.code(), Some(0), "{done:?}");
    let read = |name: &str| std::fs::read_to_string(pwm.join(name)).unwrap();
    assert_eq!(read("period"), "40000");
    assert_eq!(read("duty_cycle"), "16000");
    assert_eq!(read("enable"), "1");

    let bad = hook(
        root.path(),
        &[("CURVYO_EVENT", "set"), ("CURVYO_ARGS", "0 1 40000")],
    );
    assert_eq!(bad.status.code(), Some(2), "{bad:?}");
    assert!(String::from_utf8_lossy(&bad.stderr).starts_with("pwm-sysfs: bad "));

    let missing = tempfile::tempdir().unwrap();
    std::fs::create_dir(missing.path().join("pwmchip0")).unwrap();
    let failed = hook(missing.path(), &set);
    assert_eq!(failed.status.code(), Some(3), "{failed:?}");
    assert!(String::from_utf8_lossy(&failed.stderr).starts_with("pwm-sysfs: "));
}
