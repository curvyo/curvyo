//! The settings `metrics.listen` and `metrics.token_file` (yccg-cloud criterion 98, adrs.md §e.3):
//! where the metrics endpoint listens and the token a scrape must send, read from its file.

use std::fmt;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::path::Path;

use crate::config::ConfigError;

/// The keys of `[metrics]`.
pub(crate) const METRICS_KEYS: &[&str] = &["listen", "token_file"];
/// The most bytes of the token file's content.
const TOKEN_MAX: usize = 4096;
/// The fewest bytes of the token: a guessable token protects nothing.
const TOKEN_MIN: usize = 16;

/// The token a scrape sends as `Authorization: Bearer <token>`; never printed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct MetricsToken(String);

impl MetricsToken {
    /// The token's text, for the comparison only.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for MetricsToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[secret]")
    }
}

/// The metrics endpoint: on when `metrics.listen` is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricsConfig {
    /// Where it listens, used as it is (criterion 129).
    pub listen: SocketAddr,
    /// The token (empty when the operator's command did not read it).
    pub token: MetricsToken,
}

/// The endpoint from the two settings; `None` when `metrics.listen` is unset.
///
/// # Errors
/// A listen address that does not parse, a listen address without a token file or the other way
/// round, a token file that cannot be read or holds no token of 16 to 4096 bytes of text.
pub(crate) fn metrics(
    listen: Option<String>,
    token_file: Option<String>,
    read_secrets: bool,
) -> Result<Option<MetricsConfig>, ConfigError> {
    let bad = |key: &str, reason: String| ConfigError::BadValue {
        key: key.to_owned(),
        reason,
    };
    let (listen, token_file) = match (listen, token_file) {
        (None, None) => return Ok(None),
        (Some(listen), Some(file)) => (listen, file),
        (Some(_), None) => {
            return Err(bad(
                "metrics.token_file",
                "must be set when metrics.listen is".to_owned(),
            ));
        }
        (None, Some(_)) => {
            return Err(bad(
                "metrics.listen",
                "must be set when metrics.token_file is".to_owned(),
            ));
        }
    };
    let listen = listen
        .trim()
        .parse()
        .map_err(|_| bad("metrics.listen", "is not an address:port".to_owned()))?;
    let token = if read_secrets {
        read_token(&token_file)?
    } else {
        MetricsToken::default()
    };
    Ok(Some(MetricsConfig { listen, token }))
}

fn read_token(path: &str) -> Result<MetricsToken, ConfigError> {
    let bad = |reason: String| ConfigError::BadValue {
        key: "metrics.token_file".to_owned(),
        reason,
    };
    let bytes = std::fs::read(Path::new(path)).map_err(|e| {
        bad(match e.kind() {
            ErrorKind::PermissionDenied => format!("{path}: permission denied"),
            ErrorKind::NotFound => format!("{path}: no such file"),
            other => format!("{path}: {}", other.to_string().to_lowercase()),
        })
    })?;
    let bytes = bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .unwrap_or(&bytes);
    match std::str::from_utf8(bytes) {
        Ok(text)
            if (TOKEN_MIN..=TOKEN_MAX).contains(&text.len())
                && !text.chars().any(|c| c.is_whitespace() || c.is_control()) =>
        {
            Ok(MetricsToken(text.to_owned()))
        }
        _ => Err(bad(format!(
            "{path} must hold {TOKEN_MIN} to {TOKEN_MAX} bytes of text without spaces"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_or_neither() {
        assert_eq!(metrics(None, None, true).unwrap(), None);
        let only_listen = metrics(Some("127.0.0.1:9090".into()), None, true).unwrap_err();
        assert_eq!(
            only_listen.to_string(),
            "setting `metrics.token_file` must be set when metrics.listen is"
        );
        let only_file = metrics(None, Some("/x".into()), true).unwrap_err();
        assert_eq!(
            only_file.to_string(),
            "setting `metrics.listen` must be set when metrics.token_file is"
        );
    }

    #[test]
    fn the_token_is_read_from_its_file_and_never_printed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("token");
        std::fs::write(&path, "scrape-token-0123456789\n").unwrap();
        let config = metrics(
            Some("0.0.0.0:9090".into()),
            Some(path.display().to_string()),
            true,
        )
        .unwrap()
        .unwrap();
        assert_eq!(config.listen, "0.0.0.0:9090".parse().unwrap());
        assert_eq!(config.token.expose(), "scrape-token-0123456789");
        assert!(!format!("{config:?}").contains("scrape-token"));
        std::fs::write(&path, "short\n").unwrap();
        let short = metrics(
            Some("127.0.0.1:9090".into()),
            Some(path.display().to_string()),
            true,
        )
        .unwrap_err()
        .to_string();
        assert!(short.contains("16 to 4096 bytes"), "{short}");
        assert!(!short.contains("short\n"));
    }
}
