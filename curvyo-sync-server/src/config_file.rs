//! The settings file (ADR 1zr0 decision 4): a TOML file read once at start into the same flat
//! `key → text` form as the environment, every key known and every value of its kind.

use std::collections::BTreeMap;
use std::path::Path;

use crate::config::{ConfigError, INSTANCE_KEYS, KEYS, LIMIT_KEYS};
use crate::config_accounts::RawTables;
use crate::config_metrics::METRICS_KEYS;

/// The file's settings by flat key (`listen`, `limits.record_burst`), each as the text the
/// environment variable would hold (a list joined by commas), and its `[[oidc]]` and `[[admin]]`
/// tables, which only the file can hold.
///
/// # Errors
/// An unreadable file, TOML that does not parse, an unknown key or a value of the wrong kind.
pub(crate) fn read(path: &Path) -> Result<(BTreeMap<String, String>, RawTables), ConfigError> {
    let file = |reason: String| ConfigError::File {
        path: path.to_owned(),
        reason,
    };
    let text = std::fs::read_to_string(path).map_err(|e| file(e.to_string()))?;
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| file(e.message().to_owned()))?;
    let mut flat = BTreeMap::new();
    let mut tables = RawTables::default();
    for (key, value) in table {
        if key == "oidc" || key == "admin" {
            let entries = array_of_tables(&key, value)?;
            if key == "oidc" {
                tables.oidc = entries;
            } else {
                tables.admin = entries;
            }
            continue;
        }
        let table_keys = match key.as_str() {
            "limits" => Some(LIMIT_KEYS),
            "metrics" => Some(METRICS_KEYS),
            _ => None,
        };
        if let Some(known) = table_keys {
            let toml::Value::Table(entries) = value else {
                return Err(bad_kind(&key, "a table"));
            };
            for (name, value) in entries {
                let flat_key = format!("{key}.{name}");
                if !known.contains(&name.as_str()) {
                    return Err(ConfigError::UnknownKey(flat_key));
                }
                flat.insert(flat_key.clone(), scalar(&flat_key, &value)?);
            }
            continue;
        }
        if INSTANCE_KEYS.contains(&key.as_str()) {
            return Err(ConfigError::InstanceSetting(key));
        }
        if !KEYS.contains(&key.as_str()) {
            return Err(ConfigError::UnknownKey(key));
        }
        let text = match value {
            toml::Value::Array(items) if key == "trusted_proxies" => items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad_kind(&key, "a list of texts"))?
                .join(","),
            value => scalar(&key, &value)?,
        };
        flat.insert(key, text);
    }
    Ok((flat, tables))
}

/// A `[[name]]` array of tables.
fn array_of_tables(key: &str, value: toml::Value) -> Result<Vec<toml::Table>, ConfigError> {
    let toml::Value::Array(items) = value else {
        return Err(bad_kind(key, "a list of [[tables]]"));
    };
    items
        .into_iter()
        .map(|item| match item {
            toml::Value::Table(table) => Ok(table),
            _ => Err(bad_kind(key, "a list of [[tables]]")),
        })
        .collect()
}

/// A text, integer or boolean as its text.
fn scalar(key: &str, value: &toml::Value) -> Result<String, ConfigError> {
    match value {
        toml::Value::String(text) => Ok(text.clone()),
        toml::Value::Integer(n) => Ok(n.to_string()),
        toml::Value::Boolean(b) => Ok(b.to_string()),
        _ => Err(bad_kind(key, "a text, a number or true/false")),
    }
}

fn bad_kind(key: &str, wanted: &str) -> ConfigError {
    ConfigError::BadValue {
        key: key.to_owned(),
        reason: format!("must be {wanted}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_text(text: &str) -> Result<BTreeMap<String, String>, ConfigError> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cloud.toml");
        std::fs::write(&path, text).unwrap();
        read(&path).map(|(flat, _)| flat)
    }

    #[test]
    fn keys_flatten_to_the_environment_form() {
        let flat = read_text(
            "listen = \"127.0.0.1:9000\"\ntrusted_proxies = [\"127.0.0.1/32\", \"::1\"]\n\
             [limits]\nrecord_burst = 50\n",
        )
        .unwrap();
        assert_eq!(flat["listen"], "127.0.0.1:9000");
        assert_eq!(flat["trusted_proxies"], "127.0.0.1/32,::1");
        assert_eq!(flat["limits.record_burst"], "50");
    }

    /// An unknown key, also inside `[limits]`, and a secret given as text are refused.
    #[test]
    fn unknown_keys_and_wrong_kinds_are_refused() {
        for (text, key) in [
            ("lisen = \"x\"", "lisen"),
            ("[limits]\nrecords = 5", "limits.records"),
            ("client_secret = \"s3cret\"", "client_secret"),
        ] {
            assert_eq!(
                read_text(text),
                Err(ConfigError::UnknownKey(key.to_owned()))
            );
        }
        assert!(matches!(
            read_text("trusted_proxies = [1]"),
            Err(ConfigError::BadValue { .. })
        ));
        assert!(matches!(
            read_text("limits = 3"),
            Err(ConfigError::BadValue { .. })
        ));
        assert!(matches!(
            read_text("listen = ["),
            Err(ConfigError::File { .. })
        ));
    }
}
