//! The precedence of flags, environment and settings file, and each setting's checks.

use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |key| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

/// A settings file holding `text`; keep the directory alive while it is read.
fn file(text: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cloud.toml");
    std::fs::write(&path, text).unwrap();
    let path = path.to_str().unwrap().to_owned();
    (dir, path)
}

#[test]
fn defaults_without_any_setting() {
    let config = Config::from_args_and_env(args(&[]), env_of(&[])).unwrap();
    assert_eq!(config.listen, "127.0.0.1:8787".parse().unwrap());
    assert_eq!(config.data, PathBuf::from("/data"));
    assert_eq!(config.public_url, None);
    assert_eq!(config.trusted_proxies, Vec::new());
    assert_eq!(config.limits, LimitConfig::default());
    assert_eq!(config.web, None);
    assert_eq!(config.name, None);
    assert!(config.discovery, "discovery is on unless it is turned off");
}

/// `discovery` (ADR 49wc decision 10): file key, variable and flag, a flag over the variable over
/// the file; only `true` and `false` are values.
#[test]
fn discovery_has_a_file_key_a_variable_and_a_flag() {
    let (_dir, path) = file("discovery = false\n");
    let from_file = Config::from_args_and_env(args(&["--config", &path]), env_of(&[])).unwrap();
    assert!(!from_file.discovery);
    let env = env_of(&[("CURVYO_SYNC_DISCOVERY", "true")]);
    let over_file = Config::from_args_and_env(args(&["--config", &path]), env).unwrap();
    assert!(over_file.discovery, "the variable wins over the file");
    let env = env_of(&[("CURVYO_SYNC_DISCOVERY", "true")]);
    let flag = Config::from_args_and_env(args(&["--discovery", "false"]), env).unwrap();
    assert!(!flag.discovery, "the flag wins over the variable");
    let inline = Config::from_args_and_env(args(&["--discovery=false"]), env_of(&[])).unwrap();
    assert!(!inline.discovery);
    for bad in ["yes", "1", "", "off"] {
        let env = env_of(&[("CURVYO_SYNC_DISCOVERY", bad)]);
        assert!(
            matches!(
                Config::from_args_and_env(args(&[]), env),
                Err(ConfigError::BadValue { .. })
            ),
            "{bad:?}"
        );
    }
}

/// ADR 7xv5 decision 5, criterion 129: an address set by any source is used as it is, a
/// wildcard address included; there is no refusal and no extra setting.
#[test]
fn an_explicit_address_is_used_whatever_it_is() {
    for listen in [
        "0.0.0.0:8787",
        "[::]:8787",
        "192.168.1.20:8787",
        "127.0.0.1:1",
    ] {
        let flag = Config::from_args_and_env(args(&["--listen", listen]), env_of(&[])).unwrap();
        assert_eq!(flag.listen, listen.parse().unwrap());
        let env = env_of(&[("CURVYO_SYNC_LISTEN", listen)]);
        assert_eq!(
            Config::from_args_and_env(args(&[]), env).unwrap().listen,
            listen.parse().unwrap()
        );
        let (_dir, path) = file(&format!("listen = \"{listen}\""));
        let config = Config::from_args_and_env(args(&["--config", &path]), env_of(&[])).unwrap();
        assert_eq!(config.listen, listen.parse().unwrap());
    }
}

/// Criterion 35 and ADR 1zr0 decision 4: flag over environment over file over default.
#[test]
fn a_flag_wins_over_the_environment_and_the_environment_over_the_file() {
    let (_dir, path) = file(
        "listen = \"127.0.0.1:6000\"\ndata = \"/file\"\n\
         [limits]\nrecord_burst = 7\nadmission_ms = 3000\n",
    );
    let env = env_of(&[
        (CONFIG_VARIABLE, &path),
        ("CURVYO_SYNC_LISTEN", "127.0.0.1:9000"),
        ("CURVYO_SYNC_DATA", "/srv/relay"),
        ("CURVYO_SYNC_LIMITS_RECORD_BURST", "9"),
    ]);
    let config = Config::from_args_and_env(
        args(&["--listen", "127.0.0.1:7000", "--data=/tmp/rooms"]),
        &env,
    )
    .unwrap();
    assert_eq!(config.listen, "127.0.0.1:7000".parse().unwrap());
    assert_eq!(config.data, PathBuf::from("/tmp/rooms"));
    assert_eq!(config.limits.record_burst, 9);
    assert_eq!(config.limits.admission_ms, 3000);
    let config = Config::from_args_and_env(args(&[]), &env).unwrap();
    assert_eq!(config.listen, "127.0.0.1:9000".parse().unwrap());
    assert_eq!(config.data, PathBuf::from("/srv/relay"));
}

/// Criterion 100: every process setting can be set in the file and by its variable; the
/// settings of later slices (`log_level`) are not known yet and are refused (architect review
/// S4); `web` and `name` came with a2, `discovery` with a3.
#[test]
fn every_setting_has_a_file_key_and_a_variable() {
    let (_dir, path) = file(
        "public_url = \"https://cloud.example.com\"\n\
         trusted_proxies = [\"127.0.0.1/32\", \"fd00::/8\"]\n\
         [limits]\nfailed_proof_window_ms = 30000\n",
    );
    let config = Config::from_args_and_env(args(&["--config", &path]), env_of(&[])).unwrap();
    assert_eq!(
        config.public_url.unwrap().to_string(),
        "https://cloud.example.com"
    );
    assert_eq!(config.trusted_proxies.len(), 2);
    assert_eq!(config.limits.failed_proof_window_ms, 30_000);
    let env = env_of(&[
        ("CURVYO_SYNC_PUBLIC_URL", "http://localhost:8787"),
        ("CURVYO_SYNC_TRUSTED_PROXIES", "127.0.0.1, ::1"),
    ]);
    let config = Config::from_args_and_env(args(&[]), env).unwrap();
    assert!(!config.public_url.unwrap().is_https());
    assert_eq!(config.trusted_proxies.len(), 2);
    for key in KEYS {
        assert!(variable(key).starts_with("CURVYO_SYNC_"));
    }
    assert_eq!(
        variable("limits.record_burst"),
        "CURVYO_SYNC_LIMITS_RECORD_BURST"
    );
    let (_dir, path) = file("web = \"/srv/web\"\nname = \"Workshop\"\n");
    let config = Config::from_args_and_env(args(&["--config", &path]), env_of(&[])).unwrap();
    assert_eq!(config.web, Some(PathBuf::from("/srv/web")));
    assert_eq!(config.name.as_deref(), Some("Workshop"));
    let env = env_of(&[("CURVYO_SYNC_WEB", "/w"), ("CURVYO_SYNC_NAME", " Shop ")]);
    let config = Config::from_args_and_env(args(&[]), env).unwrap();
    assert_eq!(config.web, Some(PathBuf::from("/w")));
    assert_eq!(config.name.as_deref(), Some("Shop"));
    let (_dir, path) = file("log_level = \"info\"");
    let refused = Config::from_args_and_env(args(&["--config", &path]), env_of(&[]));
    assert!(matches!(refused, Err(ConfigError::UnknownKey(_))));
}

/// Tester defect: a value given with an unknown flag is never echoed.
#[test]
fn an_unknown_flag_is_named_without_its_value() {
    let error = Config::from_args_and_env(args(&["--client-secret=hunter2"]), env_of(&[]))
        .unwrap_err()
        .to_string();
    assert_eq!(error, "unknown argument `--client-secret`");
    let error = Config::from_args_and_env(args(&["hunter2"]), env_of(&[]))
        .unwrap_err()
        .to_string();
    assert!(!error.contains("hunter2"), "{error}");
}

#[test]
fn wrong_settings_are_refused() {
    let none = env_of(&[]);
    assert_eq!(
        Config::from_args_and_env(args(&["--name", "x"]), &none),
        Err(ConfigError::UnknownArgument("--name".to_owned()))
    );
    assert_eq!(
        Config::from_args_and_env(args(&["--data"]), &none),
        Err(ConfigError::MissingValue("--data".to_owned()))
    );
    assert_eq!(
        Config::from_args_and_env(args(&["--listen", "localhost"]), &none),
        Err(ConfigError::BadListen("localhost".to_owned()))
    );
    for (key, value) in [
        ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.example.com/path"),
        ("CURVYO_SYNC_PUBLIC_URL", "https://"),
        ("CURVYO_SYNC_TRUSTED_PROXIES", "10.0.0.0/40"),
        ("CURVYO_SYNC_PUBLIC_URL", "http://cloud.example.com"),
        ("CURVYO_SYNC_LIMITS_RECORD_BURST", "-1"),
        ("CURVYO_SYNC_NAME", "  "),
        ("CURVYO_SYNC_NAME", "a\nb"),
        ("CURVYO_SYNC_NAME", &"x".repeat(65)),
    ] {
        let result = Config::from_args_and_env(args(&[]), env_of(&[(key, value)]));
        assert!(
            matches!(result, Err(ConfigError::BadValue { .. })),
            "{key}={value}"
        );
    }
    let (_dir, path) = file("plain_lan_ok = true");
    assert_eq!(
        Config::from_args_and_env(args(&["--config", &path]), &none),
        Err(ConfigError::UnknownKey("plain_lan_ok".to_owned()))
    );
    assert!(matches!(
        Config::from_args_and_env(args(&["--config", "/nonexistent/cloud.toml"]), &none),
        Err(ConfigError::File { .. })
    ));
}

/// Criterion 1: the public URL or the line saying there is none; the Proposal warning when an
/// https public URL has no trusted proxy.
#[test]
fn the_start_lines_name_the_public_url() {
    let config = Config::from_args_and_env(args(&[]), env_of(&[])).unwrap();
    assert_eq!(
        config.start_lines(),
        vec!["No public URL set: login and discovery are off."]
    );
    let env = env_of(&[("CURVYO_SYNC_PUBLIC_URL", "https://cloud.example.com")]);
    let lines = Config::from_args_and_env(args(&[]), env)
        .unwrap()
        .start_lines();
    assert_eq!(lines[0], "public URL https://cloud.example.com");
    assert!(lines[1].contains("trusted_proxies"));
    let env = env_of(&[
        ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.example.com"),
        ("CURVYO_SYNC_TRUSTED_PROXIES", "127.0.0.1/32"),
    ]);
    let lines = Config::from_args_and_env(args(&[]), env)
        .unwrap()
        .start_lines();
    assert_eq!(lines, vec!["public URL https://cloud.example.com"]);
}
