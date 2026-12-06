//! `connector.toml`: the configuration on disk in TOML, read, validated and written (A16, A31;
//! addendum D8). Written to a temporary file and renamed; it is the commit point of a setup.

use std::path::{Path, PathBuf};

use curvyo_connector_core::{ConfigError, ConnectorConfig};

use crate::identity::{make_dir, write_private};

/// The file name in the state directory.
pub const CONFIG_FILE: &str = "connector.toml";

/// Why a configuration file could not be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigFileError {
    /// Reading or writing failed.
    #[error("{}: {source}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// Not TOML of a configuration (syntax, an unknown or missing field).
    #[error("line {line}: {message}")]
    Syntax {
        /// The line the parser names, from 1.
        line: usize,
        /// The parser's words.
        message: String,
    },
    /// A field breaks a rule of A16.
    #[error(transparent)]
    Invalid(#[from] ConfigError),
}

/// Reads and validates a configuration from TOML text.
///
/// # Errors
/// [`ConfigFileError::Syntax`] or [`ConfigFileError::Invalid`].
pub fn parse(text: &str) -> Result<ConnectorConfig, ConfigFileError> {
    let config: ConnectorConfig = toml::from_str(text).map_err(|e| {
        let at = e.span().map_or(0, |s| s.start);
        let line = text
            .get(..at)
            .map_or(1, |head| head.matches('\n').count() + 1);
        ConfigFileError::Syntax {
            line,
            message: e.message().trim().to_owned(),
        }
    })?;
    config.validate()?;
    Ok(config)
}

/// The configuration as TOML, as `connector.toml` holds it and `curvyoctl get-config` prints it.
///
/// # Panics
/// Never: a configuration is strings, numbers and one table.
#[must_use]
pub fn to_text(config: &ConnectorConfig) -> String {
    // invariant: a configuration is strings, numbers and one table, which TOML always writes.
    #[allow(clippy::expect_used)]
    toml::to_string(config).expect("a configuration is TOML")
}

/// The configuration in the state directory `dir`; `None` when there is no file (maintenance).
///
/// # Errors
/// [`ConfigFileError`]: an unreadable, damaged or invalid file refuses the start (D8).
pub fn load(dir: &Path) -> Result<Option<ConnectorConfig>, ConfigFileError> {
    let path = dir.join(CONFIG_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ConfigFileError::Io { path, source }),
    }
}

/// Writes the configuration into `dir` (temporary file, sync, rename, sync of the directory).
///
/// # Errors
/// [`ConfigFileError::Io`].
pub fn store(dir: &Path, config: &ConnectorConfig) -> Result<(), ConfigFileError> {
    let path = dir.join(CONFIG_FILE);
    let io = |source| ConfigFileError::Io {
        path: path.clone(),
        source,
    };
    make_dir(dir).map_err(io)?;
    // The format is the lowest that holds the file's keys (`specs/0173` NT4), whoever writes it.
    let text = to_text(&config.clone().with_needed_format());
    write_private(&path, text.as_bytes()).map_err(io)?;
    sync_dir(dir).map_err(io)
}

/// Syncs the directory entry, so a rename survives a power loss.
///
/// # Errors
/// The I/O error.
pub fn sync_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(dir)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_core::ControllerConfig;

    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/tests/fixtures/config/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a16_the_toml_spellings_match_their_goldens() {
        let grbl = parse(&fixture("connector_grbl.toml")).unwrap();
        assert_eq!(
            grbl.controller,
            ControllerConfig::GrblSerial {
                port: "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0".into(),
                baud: 115_200,
                spindle: false,
                homing_timeout_s: 120,
            }
        );
        assert_eq!(to_text(&grbl), fixture("connector_grbl.toml"));
        let fake = parse(&fixture("connector_fake.toml")).unwrap();
        assert_eq!(to_text(&fake), fixture("connector_fake.toml"));
    }

    #[test]
    fn c101_spindle_is_read_written_and_reaches_the_controller() {
        let text = "format = 2\nname = \"router\"\n\n[controller]\nkind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 115200\nspindle = true\n";
        let config = parse(text).unwrap();
        assert!(matches!(
            config.controller,
            ControllerConfig::GrblSerial { spindle: true, .. }
        ));
        assert!(to_text(&config).contains("spindle = true"));
        let choice =
            crate::controllers::controller_for(&config.controller, crate::grbl::Timing::default());
        assert!(matches!(
            choice,
            crate::hub::ControllerChoice::Serial(crate::hub::SerialSettings { spindle: true, .. })
        ));
        // Without the key the laser guard stays (the default), and nothing is written for it.
        let laser = parse(&fixture("connector_grbl.toml")).unwrap();
        assert!(!to_text(&laser).contains("spindle"));
        // A key this version does not know is refused, not ignored (criterion 104).
        assert!(parse(&text.replace("spindle", "spindel")).is_err());
    }

    #[test]
    fn the_new_keys_of_0169_match_their_golden_and_are_left_out_at_their_defaults() {
        let config = parse(&fixture("connector_grbl_0169.toml")).unwrap();
        assert!(config.require_home);
        assert_eq!(config.log_level, curvyo_connector_core::LogLevel::Debug);
        assert_eq!(
            config.controller,
            ControllerConfig::GrblSerial {
                port: "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0".into(),
                baud: 115_200,
                spindle: false,
                homing_timeout_s: 600
            }
        );
        assert_eq!(to_text(&config), fixture("connector_grbl_0169.toml"));
        // Absent keys read as their defaults and are not written back: the older goldens stay.
        let plain = parse(&fixture("connector_grbl.toml")).unwrap();
        assert!(!plain.require_home);
        assert_eq!(plain.log_level, curvyo_connector_core::LogLevel::Info);
        assert_eq!(to_text(&plain), fixture("connector_grbl.toml"));
    }

    #[test]
    fn the_new_keys_that_break_a_rule_are_named() {
        let head = "format = 1\nname = \"a\"\n";
        let serial = "[controller]\nkind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\n";
        for (text, expected) in [
            (
                format!("{head}{serial}homing_timeout_s = 0\n"),
                "controller.homing_timeout_s: 0 is not from 10 to 3,600",
            ),
            (
                format!("{head}{serial}homing_timeout_s = 3601\n"),
                "controller.homing_timeout_s: 3,601 is not from 10 to 3,600",
            ),
        ] {
            assert_eq!(parse(&text).unwrap_err().to_string(), expected);
        }
        // Wrong kinds and unknown values are refused by the parser, which names the key or value;
        // an older connector without the key refuses the file the same way (`deny_unknown_fields`).
        let cases = [
            (
                format!("{head}log_level = \"loud\"\n[controller]\nkind = \"fake\"\n"),
                "loud",
            ),
            (
                format!("{head}require_home = \"yes\"\n[controller]\nkind = \"fake\"\n"),
                "boolean",
            ),
            (
                format!("{head}[controller]\nkind = \"fake\"\nhoming_timeout_s = 60\n"),
                "homing_timeout_s",
            ),
        ];
        for (text, word) in cases {
            match parse(&text).unwrap_err() {
                ConfigFileError::Syntax { message, .. } => {
                    assert!(message.contains(word), "{message}");
                }
                other => panic!("{other:?}"),
            }
        }
        let message = parse(&format!(
            "{head}log_level = \"loud\"\n[controller]\nkind = \"fake\"\n"
        ))
        .unwrap_err()
        .to_string();
        for allowed in ["error", "warn", "info", "debug"] {
            assert!(message.contains(allowed), "{message}");
        }
    }

    #[test]
    fn a_fault_names_the_line_or_the_field() {
        let text = "format = 1\nname = \"a\"\n[controller]\nkind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 0\n";
        assert_eq!(
            parse(text).unwrap_err().to_string(),
            "controller.baud: 0 is not from 1 to 4,000,000"
        );
        let text = "format = 1\nname = \"a\"\ncolour = \"red\"\n[controller]\nkind = \"fake\"\n";
        match parse(text).unwrap_err() {
            ConfigFileError::Syntax { line, message } => {
                assert_eq!(line, 3, "{message}");
                assert!(message.contains("colour"), "{message}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parse("name = [").unwrap_err(),
            ConfigFileError::Syntax { line: 1, .. }
        ));
    }

    #[test]
    fn a_stored_file_is_private_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).unwrap().is_none());
        let config = parse(&fixture("connector_fake.toml")).unwrap();
        store(dir.path(), &config).unwrap();
        assert_eq!(load(dir.path()).unwrap(), Some(config));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(dir.path().join(CONFIG_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::write(dir.path().join(CONFIG_FILE), "format = 1\n").unwrap();
        assert!(load(dir.path()).is_err());
    }
}
