//! yccg-cloud criterion 100 (plan E1.2): `--help` lists every setting with its variable and
//! default, and a started server holds no secret in its arguments or its environment: the
//! provider's client secret and the metrics token are given as file paths only.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_curvyo-sync-server");
const CLIENT_SECRET: &str = "client-secret-marker-e1s7";
const TOKEN: &str = "metrics-token-marker-e1s7";

#[test]
fn e1_100_help_names_every_variable_of_the_guide() {
    let output = Command::new(BIN).arg("--help").output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8(output.stdout).unwrap();
    for (key, default) in curvyo_sync_server::settings_table() {
        let line = help
            .lines()
            .find(|l| l.trim_start().starts_with(&format!("{key} ")))
            .unwrap_or_else(|| panic!("{key} not in --help:\n{help}"));
        assert!(line.contains(&curvyo_sync_server::variable(&key)), "{line}");
        assert!(line.trim_end().ends_with(&default), "{line}");
    }
}

#[test]
fn e1_100_no_secret_is_in_the_arguments_or_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("secret"), format!("{CLIENT_SECRET}\n")).unwrap();
    std::fs::write(dir.path().join("token"), format!("{TOKEN}\n")).unwrap();
    std::fs::create_dir(dir.path().join("data")).unwrap();
    let config = dir.path().join("cloud.toml");
    std::fs::write(
        &config,
        format!(
            "public_url = \"https://cloud.test\"\ntrusted_proxies = [\"127.0.0.1/32\"]\n\
             [metrics]\nlisten = \"127.0.0.1:0\"\ntoken_file = \"{token}\"\n\
             [[oidc]]\nid = \"test\"\nname = \"Test\"\nissuer = \"http://127.0.0.1:9\"\n\
             client_id = \"curvyo\"\nclient_secret_file = \"{secret}\"\n",
            token = dir.path().join("token").display(),
            secret = dir.path().join("secret").display(),
        ),
    )
    .unwrap();
    let mut child = Command::new(BIN)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .arg("--data")
        .arg(dir.path().join("data"))
        .env("CURVYO_SYNC_CONFIG", &config)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains(" event=listening ") {
        line.clear();
        assert!(
            stdout.read_line(&mut line).unwrap() > 0,
            "the server exited"
        );
    }
    let proc = format!("/proc/{}", child.id());
    let cmdline = std::fs::read(format!("{proc}/cmdline")).unwrap();
    let environ = std::fs::read(format!("{proc}/environ")).unwrap();
    let _ = child.kill();
    let _ = child.wait();
    for secret in [CLIENT_SECRET, TOKEN] {
        for (what, bytes) in [("arguments", &cmdline), ("environment", &environ)] {
            assert!(
                !bytes.windows(secret.len()).any(|w| w == secret.as_bytes()),
                "{secret} in the {what}"
            );
        }
    }
    assert!(
        String::from_utf8_lossy(&environ).contains("CURVYO_SYNC_CONFIG="),
        "the control: the environment was read"
    );
}

/// The architect's condition on the environment trust roots (2026-12-24): a misspelt
/// `CURVYO_SYNC_OIDC_*` key or an admin number out of range stops the start with exit 2 and
/// names the variable, for the server and for the operator's command.
#[test]
fn e1_100_a_misspelt_trust_root_variable_stops_the_start() {
    let dir = tempfile::tempdir().unwrap();
    for (name, args) in [
        ("CURVYO_SYNC_OIDC_1_ISUER", vec!["--listen", "127.0.0.1:0"]),
        ("CURVYO_SYNC_ADMIN_65_SUBJECT", vec!["admin", "rooms"]),
    ] {
        let output = Command::new(BIN)
            .args(&args)
            .env("CURVYO_SYNC_DATA", dir.path())
            .env(name, "x")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{name}: {output:?}");
        let err = String::from_utf8(output.stderr).unwrap();
        assert!(err.contains(&format!("unknown setting `{name}`")), "{err}");
    }
}
