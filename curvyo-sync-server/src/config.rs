//! The server's process settings (ADR 1zr0 decision 4): flags, `CURVYO_SYNC_<KEY>` environment
//! variables and the settings file, a flag winning over the environment, the environment over
//! the file, the file over the defaults.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;

use curvyo_account_core::AdminName;
use curvyo_sync_core::LimitConfig;

use crate::config_accounts::{self, ADMIN_KEYS, OIDC_KEYS, OidcProvider};
use crate::config_file;
use crate::config_metrics::{self, METRICS_KEYS, MetricsConfig};
use crate::forwarded::TrustedProxy;
use crate::log::Level;
use crate::public_url::PublicUrl;

/// The listen address when no source sets one: loopback, so nothing on another computer can
/// reach a server nobody configured (R-SYS-015, ADR 7xv5 decision 5). An address the operator
/// sets is used as it is, loopback or not.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8787";
/// The data directory when no source sets one.
pub const DEFAULT_DATA: &str = "/data";
/// The environment variable naming the settings file (the flag is `--config`).
pub const CONFIG_VARIABLE: &str = "CURVYO_SYNC_CONFIG";

/// The most characters of the setting `name`.
pub(crate) const NAME_CHARS_MAX: usize = 64;

/// The usage text printed for a wrong command line.
pub const USAGE: &str = "usage: curvyo-sync-server [healthcheck] [--help] [--config <file>] \
     [--listen <address:port>] [--data <directory>] [--discovery <true|false>]\n\
     every setting of the file is also CURVYO_SYNC_<KEY> (limits.x: CURVYO_SYNC_LIMITS_X); \
     a flag wins over the environment, the environment over the file";

/// The keys of the settings file outside `[limits]`.
pub(crate) const KEYS: &[&str] = &[
    "listen",
    "data",
    "public_url",
    "trusted_proxies",
    "web",
    "name",
    "discovery",
    "log_level",
];
/// The keys the settings file refuses as instance settings, stored in the data directory.
pub(crate) const INSTANCE_KEYS: &[&str] = &[
    "room_quota",
    "total_quota",
    "login",
    "create_on_first_login",
    "grace_days",
    "grace_end",
];

/// The keys of `[limits]` (ADR 17n3 decision 6).
pub(crate) const LIMIT_KEYS: &[&str] = &[
    "unauthenticated_per_source",
    "unauthenticated_total",
    "admission_ms",
    "failed_proofs",
    "failed_proof_window_ms",
    "refusal_ms",
    "records_per_second",
    "record_burst",
];

/// Everything the server needs to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The address the WebSocket and `/healthz` listen on.
    pub listen: SocketAddr,
    /// The one directory holding every room (criterion 38).
    pub data: PathBuf,
    /// The address the cloud is reached at from outside; none: only this computer.
    pub public_url: Option<PublicUrl>,
    /// The proxies whose `X-Forwarded-For` is read (ADR 49wc decision 3); empty: none.
    pub trusted_proxies: Vec<TrustedProxy>,
    /// The web app's directory (ADR 1zr0 decision 3); none: `web/` beside the executable.
    pub web: Option<PathBuf>,
    /// The cloud's name in `/.well-known/curvyo-cloud`; none: the host of `public_url`, else "Curvyo cloud".
    pub name: Option<String>,
    /// Whether a cloud with a public URL announces itself on the local network (ADR 49wc
    /// decision 10); default on.
    pub discovery: bool,
    /// The limits against strangers.
    pub limits: LimitConfig,
    /// The `OpenID` providers (`[[oidc]]` or `CURVYO_SYNC_OIDC_<n>_<KEY>`, ADR k68q note
    /// 2026-12-14 decision 2 and its amendment 2026-12-23).
    pub oidc: Vec<OidcProvider>,
    /// Who is an admin (`[[admin]]` or `CURVYO_SYNC_ADMIN_<n>_<KEY>`).
    pub admins: Vec<AdminName>,
    /// How much the log says (criterion 99); default `info`.
    pub log_level: Level,
    /// The metrics endpoint (criterion 98); `None`, the default: off.
    pub metrics: Option<MetricsConfig>,
}

/// Why the settings are not a configuration.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// An argument that is not one of the three flags (its name only).
    #[error("unknown argument `{0}`")]
    UnknownArgument(String),
    /// A flag without its value.
    #[error("`{0}` needs a value")]
    MissingValue(String),
    /// The listen address does not parse as `address:port`.
    #[error("`{0}` is not an address:port")]
    BadListen(String),
    /// The settings file cannot be read or is not TOML.
    #[error("settings file {path}: {reason}")]
    File {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        reason: String,
    },
    /// The settings file names a key the server does not know.
    #[error("unknown setting `{0}`")]
    UnknownKey(String),
    /// The settings file names an instance setting, which lives in the data directory (ADR 1zr0
    /// decision 4).
    #[error(
        "`{0}` is an instance setting: set this in the admin view or with `curvyo-sync-server \
         admin settings set`"
    )]
    InstanceSetting(String),
    /// An `[[oidc]]` or `[[admin]]` entry is not valid; the text names the key and the provider id,
    /// never a secret.
    #[error("{0}")]
    Accounts(String),
    /// A setting's value is not of its kind.
    #[error("setting `{key}` {reason}")]
    BadValue {
        /// The setting.
        key: String,
        /// What is wrong.
        reason: String,
    },
}

impl Config {
    /// The configuration from `args` (without the program name), the environment variable
    /// lookup `env` and the settings file named by `--config` or [`CONFIG_VARIABLE`].
    ///
    /// # Errors
    /// See [`ConfigError`].
    pub fn from_args_and_env(
        args: impl IntoIterator<Item = String>,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        Self::build(args, env, true)
    }

    /// As [`Config::from_args_and_env`] without reading the providers' client secret files: the
    /// operator's command needs the data directory only and may run as another user than the
    /// server.
    ///
    /// # Errors
    /// See [`ConfigError`].
    pub fn for_command(
        args: impl IntoIterator<Item = String>,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        Self::build(args, env, false)
    }

    fn build(
        args: impl IntoIterator<Item = String>,
        env: impl Fn(&str) -> Option<String>,
        read_secrets: bool,
    ) -> Result<Self, ConfigError> {
        let flags = flags(args)?;
        let (file, tables) = match flags
            .get("config")
            .cloned()
            .or_else(|| env(CONFIG_VARIABLE))
        {
            Some(path) => config_file::read(&PathBuf::from(path))?,
            None => Default::default(),
        };
        let accounts = config_accounts::check(&tables.with_env(&env), read_secrets)?;
        let value = |key: &str| {
            flags
                .get(key)
                .cloned()
                .or_else(|| env(&variable(key)))
                .or_else(|| file.get(key).cloned())
        };
        let listen = value("listen").unwrap_or_else(|| DEFAULT_LISTEN.to_owned());
        Ok(Self {
            listen: listen.parse().map_err(|_| ConfigError::BadListen(listen))?,
            data: PathBuf::from(value("data").unwrap_or_else(|| DEFAULT_DATA.to_owned())),
            public_url: parsed(&value, "public_url")?,
            trusted_proxies: proxies(value("trusted_proxies"))?,
            web: value("web").map(PathBuf::from),
            name: name(value("name"))?,
            discovery: switch(value("discovery").as_deref(), "discovery", true)?,
            limits: limits(&value)?,
            oidc: accounts.providers,
            admins: accounts.admins,
            log_level: log_level(value("log_level").as_deref())?,
            metrics: config_metrics::metrics(
                value("metrics.listen"),
                value("metrics.token_file"),
                read_secrets,
            )?,
        })
    }

    /// The lines the server prints at start about its settings (criterion 1), after its listen
    /// address and version.
    #[must_use]
    pub fn start_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match &self.public_url {
            Some(url) => {
                lines.push(format!("public URL {url}"));
                // Proposal: with a proxy on loopback and no trusted proxy, every client shares
                // the proxy's address and one source's limits (ADR 17n3 decision 6).
                if url.is_https() && self.trusted_proxies.is_empty() {
                    lines.push(
                        "warning: every client is counted as the proxy's address; list the \
                         proxy in trusted_proxies"
                            .to_owned(),
                    );
                }
            }
            None => lines.push("No public URL set: login and discovery are off.".to_owned()),
        }
        lines
    }
}

/// Every setting of the file and the environment with its default, in the guide's order: what
/// `--help` prints and the guide's table states (criterion 100).
#[must_use]
pub fn settings_table() -> Vec<(String, String)> {
    let limits = LimitConfig::default();
    let mut rows: Vec<(String, String)> = [
        ("listen", DEFAULT_LISTEN),
        ("data", DEFAULT_DATA),
        ("public_url", "none"),
        ("web", "web/ beside the executable"),
        ("name", "the host of public_url, else Curvyo cloud"),
        ("discovery", "true"),
        ("log_level", "info"),
        ("trusted_proxies", "none"),
    ]
    .into_iter()
    .map(|(k, d)| (k.to_owned(), d.to_owned()))
    .collect();
    for (key, default) in [
        (
            "unauthenticated_per_source",
            u64::from(limits.unauthenticated_per_source),
        ),
        (
            "unauthenticated_total",
            u64::from(limits.unauthenticated_total),
        ),
        ("admission_ms", limits.admission_ms),
        ("failed_proofs", u64::from(limits.failed_proofs)),
        ("failed_proof_window_ms", limits.failed_proof_window_ms),
        ("refusal_ms", limits.refusal_ms),
        ("records_per_second", u64::from(limits.records_per_second)),
        ("record_burst", u64::from(limits.record_burst)),
    ] {
        rows.push((format!("limits.{key}"), default.to_string()));
    }
    for key in METRICS_KEYS {
        rows.push((format!("metrics.{key}"), "none".to_owned()));
    }
    for (table, keys) in [("oidc", OIDC_KEYS), ("admin", ADMIN_KEYS)] {
        for key in keys {
            rows.push((format!("{table}.<n>.{key}"), "none".to_owned()));
        }
    }
    rows
}

/// The text of `--help`: the usage and every setting with its variable and default.
#[must_use]
pub fn help() -> String {
    let mut text = format!("{USAGE}\n\nsettings (file key, environment variable, default):\n");
    for (key, default) in settings_table() {
        let _ = writeln!(text, "  {key:<34} {:<46} {default}", variable(&key));
    }
    text.push_str(
        "  oidc.<n> and admin.<n> are the file's n-th [[oidc]] and [[admin]] entry (n from 1); \
         entries in the environment replace the file's\n\
         instance settings (login, quotas, grace, account creation): admin view or \
         `curvyo-sync-server admin settings set`\n",
    );
    text
}

/// The environment variable of a setting: `CURVYO_SYNC_` and the key in capitals, `.` as `_`.
#[must_use]
pub fn variable(key: &str) -> String {
    format!("CURVYO_SYNC_{}", key.to_ascii_uppercase().replace('.', "_"))
}

/// The flags `--config`, `--listen`, `--data` and `--discovery`, as `--flag value` or `--flag=value`.
fn flags(args: impl IntoIterator<Item = String>) -> Result<BTreeMap<String, String>, ConfigError> {
    let mut found = BTreeMap::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) => (flag.to_owned(), Some(value.to_owned())),
            None => (arg.clone(), None),
        };
        let key = match flag.as_str() {
            "--config" => "config",
            "--listen" => "listen",
            "--data" => "data",
            "--discovery" => "discovery",
            // Only a flag's name is echoed, never a value (it could be a secret).
            _ if flag.starts_with("--") => return Err(ConfigError::UnknownArgument(flag)),
            _ => {
                return Err(ConfigError::UnknownArgument(
                    "a value without its flag".to_owned(),
                ));
            }
        };
        let value = match inline {
            Some(value) => value,
            None => args.next().ok_or(ConfigError::MissingValue(flag))?,
        };
        found.insert(key.to_owned(), value);
    }
    Ok(found)
}

/// A setting parsed by its type's `FromStr`, `None` when unset.
fn parsed<T: std::str::FromStr>(
    value: &impl Fn(&str) -> Option<String>,
    key: &str,
) -> Result<Option<T>, ConfigError>
where
    T::Err: std::fmt::Display,
{
    value(key)
        .map(|text| {
            text.parse::<T>().map_err(|e| ConfigError::BadValue {
                key: key.to_owned(),
                reason: format!("is not valid: {e}"),
            })
        })
        .transpose()
}

/// The cloud's name: 1 to 64 characters, no control character (it is shown in apps and
/// announced on the network).
fn name(text: Option<String>) -> Result<Option<String>, ConfigError> {
    let Some(text) = text else {
        return Ok(None);
    };
    let name = text.trim();
    let count = name.chars().count();
    if count == 0 || count > NAME_CHARS_MAX || name.chars().any(char::is_control) {
        return Err(ConfigError::BadValue {
            key: "name".to_owned(),
            reason: format!("must be 1 to {NAME_CHARS_MAX} characters without control characters"),
        });
    }
    Ok(Some(name.to_owned()))
}

/// A setting that is `true` or `false`; `default` when unset.
fn switch(text: Option<&str>, key: &str, default: bool) -> Result<bool, ConfigError> {
    match text.map(str::trim) {
        None => Ok(default),
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(_) => Err(ConfigError::BadValue {
            key: key.to_owned(),
            reason: "must be true or false".to_owned(),
        }),
    }
}

/// The setting `log_level`: one of [`Level::WORDS`]; `info` when unset.
fn log_level(text: Option<&str>) -> Result<Level, ConfigError> {
    let Some(text) = text else {
        return Ok(Level::default());
    };
    Level::parse(text).ok_or_else(|| ConfigError::BadValue {
        key: "log_level".to_owned(),
        reason: format!("must be one of {}", Level::WORDS.join(", ")),
    })
}

fn proxies(text: Option<String>) -> Result<Vec<TrustedProxy>, ConfigError> {
    let Some(text) = text else {
        return Ok(Vec::new());
    };
    text.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            entry
                .parse()
                .map_err(|e: crate::forwarded::BadProxy| ConfigError::BadValue {
                    key: "trusted_proxies".to_owned(),
                    reason: e.to_string(),
                })
        })
        .collect()
}

fn limits(value: &impl Fn(&str) -> Option<String>) -> Result<LimitConfig, ConfigError> {
    let mut limits = LimitConfig::default();
    let u32_of = |name: &str, default: u32| -> Result<u32, ConfigError> {
        Ok(parsed(value, &format!("limits.{name}"))?.unwrap_or(default))
    };
    let u64_of = |name: &str, default: u64| -> Result<u64, ConfigError> {
        Ok(parsed(value, &format!("limits.{name}"))?.unwrap_or(default))
    };
    limits.unauthenticated_per_source = u32_of(
        "unauthenticated_per_source",
        limits.unauthenticated_per_source,
    )?;
    limits.unauthenticated_total = u32_of("unauthenticated_total", limits.unauthenticated_total)?;
    limits.admission_ms = u64_of("admission_ms", limits.admission_ms)?;
    limits.failed_proofs = u32_of("failed_proofs", limits.failed_proofs)?;
    limits.failed_proof_window_ms =
        u64_of("failed_proof_window_ms", limits.failed_proof_window_ms)?;
    limits.refusal_ms = u64_of("refusal_ms", limits.refusal_ms)?;
    limits.records_per_second = u32_of("records_per_second", limits.records_per_second)?;
    limits.record_burst = u32_of("record_burst", limits.record_burst)?;
    Ok(limits)
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
