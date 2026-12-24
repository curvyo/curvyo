//! The trust roots (ADR k68q note 2026-12-14 decision 2, amended 2026-12-23): the `OpenID`
//! providers people sign in with and who is an admin, as the file's `[[oidc]]` and `[[admin]]`
//! tables or the numbered `CURVYO_SYNC_OIDC_<n>_<KEY>` and `CURVYO_SYNC_ADMIN_<n>_<KEY>` variables.

use std::fmt;
use std::io::ErrorKind;
use std::path::Path;

use curvyo_account_core::{AdminName, PROVIDER_ID_MAX, ProviderId};

use crate::config::ConfigError;

/// The most `[[oidc]]` entries.
pub(crate) const PROVIDERS_MAX: usize = 16;
/// The most `[[admin]]` entries.
pub(crate) const ADMINS_MAX: usize = 64;
/// The most bytes of an issuer.
const ISSUER_MAX: usize = 512;
/// The most bytes of a client secret file's content.
const SECRET_MAX: usize = 4096;

pub(crate) const OIDC_KEYS: &[&str] = &[
    "id",
    "name",
    "issuer",
    "client_id",
    "client_secret_file",
    "scopes",
    "email_domain",
    "group_claim",
    "allow_group",
];
pub(crate) const ADMIN_KEYS: &[&str] = &["provider", "subject", "group"];

/// A provider's client secret: read from its file, never printed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ClientSecret(String);

impl ClientSecret {
    /// The secret's text, for the token request only.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ClientSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[secret]")
    }
}

/// One `[[oidc]]` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OidcProvider {
    /// Its id (`[a-z0-9-]`).
    pub id: ProviderId,
    /// The name on the sign-in button.
    pub name: String,
    /// The issuer, as written and compared exactly.
    pub issuer: String,
    /// The client id.
    pub client_id: String,
    /// The client secret (empty when the command line did not read it).
    pub client_secret: ClientSecret,
    /// The scopes asked for, `openid` first.
    pub scopes: Vec<String>,
    /// Only a verified e-mail of this domain signs in (lower case).
    pub email_domain: Option<String>,
    /// The top-level claim holding the groups.
    pub group_claim: Option<String>,
    /// Only a member of this group signs in.
    pub allow_group: Option<String>,
}

/// The tables as the file had them, before they are checked.
#[derive(Debug, Default)]
pub(crate) struct RawTables {
    pub(crate) oidc: Vec<toml::Table>,
    pub(crate) admin: Vec<toml::Table>,
}

/// What the tables hold once checked.
pub(crate) struct Accounts {
    pub(crate) providers: Vec<OidcProvider>,
    pub(crate) admins: Vec<AdminName>,
}

impl RawTables {
    /// The tables with the environment's entries (criterion 100): `CURVYO_SYNC_OIDC_<n>_<KEY>`
    /// for `n` from 1 to 16 and `CURVYO_SYNC_ADMIN_<n>_<KEY>` for `n` from 1 to 64, `scopes` a
    /// comma-separated list; when the environment names any entry of a table, its entries replace
    /// the file's, as an environment variable replaces a file key.
    pub(crate) fn with_env(mut self, env: &impl Fn(&str) -> Option<String>) -> Self {
        let oidc = env_entries(env, "oidc", OIDC_KEYS, PROVIDERS_MAX);
        if !oidc.is_empty() {
            self.oidc = oidc;
        }
        let admin = env_entries(env, "admin", ADMIN_KEYS, ADMINS_MAX);
        if !admin.is_empty() {
            self.admin = admin;
        }
        self
    }
}

/// The entries `1..=max` of the table `name` the environment names, in their numbers' order.
fn env_entries(
    env: &impl Fn(&str) -> Option<String>,
    name: &str,
    keys: &[&str],
    max: usize,
) -> Vec<toml::Table> {
    (1..=max)
        .map(|n| {
            let mut table = toml::Table::new();
            for key in keys {
                let Some(text) = env(&crate::config::variable(&format!("{name}.{n}.{key}"))) else {
                    continue;
                };
                let value = if *key == "scopes" {
                    toml::Value::Array(
                        text.split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| toml::Value::String(s.to_owned()))
                            .collect(),
                    )
                } else {
                    toml::Value::String(text)
                };
                table.insert((*key).to_owned(), value);
            }
            table
        })
        .filter(|table| !table.is_empty())
        .collect()
}

/// Refuses an environment variable that looks like a trust root but is none: a name that begins
/// `CURVYO_SYNC_OIDC_` or `CURVYO_SYNC_ADMIN_` must be `<prefix><n>_<KEY>` with `n` from 1 to
/// 16 (providers) or 64 (admins), written without a leading zero, and `KEY` one of the table's
/// keys in capitals. A misspelt key or a number out of range would otherwise drop a provider or
/// an admin without a word (architect's condition on the environment trust roots, 2026-12-24).
///
/// # Errors
/// [`ConfigError::UnknownKey`] with the variable's name (a name is not a secret).
pub fn check_trust_root_variables<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<(), ConfigError> {
    for name in names {
        for (prefix, keys, max) in [
            ("CURVYO_SYNC_OIDC_", OIDC_KEYS, PROVIDERS_MAX),
            ("CURVYO_SYNC_ADMIN_", ADMIN_KEYS, ADMINS_MAX),
        ] {
            let Some(rest) = name.strip_prefix(prefix) else {
                continue;
            };
            let known = rest.split_once('_').is_some_and(|(n, key)| {
                let number =
                    !n.starts_with('0') && n.parse::<usize>().is_ok_and(|n| (1..=max).contains(&n));
                number && keys.iter().any(|k| k.to_ascii_uppercase() == key)
            });
            if !known {
                return Err(ConfigError::UnknownKey(name.to_owned()));
            }
        }
    }
    Ok(())
}

fn fail<T>(message: String) -> Result<T, ConfigError> {
    Err(ConfigError::Accounts(message))
}

/// A table's text value; `None` when absent.
fn text(table: &toml::Table, key: &str, label: &str) -> Result<Option<String>, ConfigError> {
    match table.get(key) {
        None => Ok(None),
        Some(toml::Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => fail(format!("{label}: {key} must be a text")),
    }
}

fn required(table: &toml::Table, key: &str, label: &str) -> Result<String, ConfigError> {
    text(table, key, label)?.map_or_else(|| fail(format!("{label}: {key} is missing")), Ok)
}

fn only_known(table: &toml::Table, known: &[&str], label: &str) -> Result<(), ConfigError> {
    match table.keys().find(|k| !known.contains(&k.as_str())) {
        Some(key) => fail(format!("{label}: unknown key {key}")),
        None => Ok(()),
    }
}

/// Checks the tables; with `read_secrets` the client secret files are read (the server), without
/// them they are left unread (the operator's command, which may run as another user).
pub(crate) fn check(raw: &RawTables, read_secrets: bool) -> Result<Accounts, ConfigError> {
    if raw.oidc.len() > PROVIDERS_MAX {
        return fail(format!("at most {PROVIDERS_MAX} [[oidc]] entries"));
    }
    if raw.admin.len() > ADMINS_MAX {
        return fail(format!("at most {ADMINS_MAX} [[admin]] entries"));
    }
    let mut providers: Vec<OidcProvider> = Vec::new();
    for (n, table) in raw.oidc.iter().enumerate() {
        let provider = provider(table, n + 1, read_secrets)?;
        if providers.iter().any(|p| p.id == provider.id) {
            return fail(format!("[[oidc]] {}: the id is used twice", provider.id));
        }
        providers.push(provider);
    }
    let mut admins = Vec::new();
    for (n, table) in raw.admin.iter().enumerate() {
        admins.push(admin(table, n + 1, &providers)?);
    }
    Ok(Accounts { providers, admins })
}

fn provider(table: &toml::Table, n: usize, read_secret: bool) -> Result<OidcProvider, ConfigError> {
    let entry = format!("[[oidc]] entry {n}");
    only_known(table, OIDC_KEYS, &entry)?;
    let raw_id = required(table, "id", &entry)?;
    let id = ProviderId::new(&raw_id).map_or_else(
        || {
            fail(format!(
                "{entry}: id must be 1 to {PROVIDER_ID_MAX} characters of a-z, 0-9 and -"
            ))
        },
        Ok,
    )?;
    let label = format!("[[oidc]] {id}");
    let name = display_name(table, &label)?;
    let issuer = required(table, "issuer", &label)?;
    issuer_ok(&issuer).or_else(|why| fail(format!("{label}: {why}")))?;
    let client_id = required(table, "client_id", &label)?;
    if !(1..=255).contains(&client_id.len())
        || !client_id.bytes().all(|b| (0x20..=0x7e).contains(&b))
    {
        return fail(format!(
            "{label}: client_id must be 1 to 255 printable ASCII characters"
        ));
    }
    let secret_file = required(table, "client_secret_file", &label)?;
    let client_secret = if read_secret {
        read_secret_file(&secret_file, &label)?
    } else {
        ClientSecret::default()
    };
    let email_domain = email_domain(table, &label)?;
    let group_claim = claim_text(table, "group_claim", &label)?;
    let allow_group = claim_text(table, "allow_group", &label)?;
    if allow_group.is_some() && group_claim.is_none() {
        return fail(format!("{label}: allow_group needs group_claim"));
    }
    let scopes = scopes(table, &label, email_domain.is_some())?;
    Ok(OidcProvider {
        id,
        name,
        issuer,
        client_id,
        client_secret,
        scopes,
        email_domain,
        group_claim,
        allow_group,
    })
}

/// The `name` of an entry: 1 to 64 characters without a control character.
fn display_name(table: &toml::Table, label: &str) -> Result<String, ConfigError> {
    let name = required(table, "name", label)?;
    if !(1..=64).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return fail(format!(
            "{label}: name must be 1 to 64 characters without control characters"
        ));
    }
    Ok(name)
}

/// The optional `email_domain`: an ASCII domain, lower-cased.
fn email_domain(table: &toml::Table, label: &str) -> Result<Option<String>, ConfigError> {
    text(table, "email_domain", label)?
        .map(|domain| {
            let ok = !domain.is_empty()
                && domain.is_ascii()
                && !domain.contains('@')
                && !domain.chars().any(|c| c.is_control() || c.is_whitespace());
            if ok {
                Ok(domain.to_ascii_lowercase())
            } else {
                fail(format!(
                    "{label}: email_domain must be an ASCII domain like example.org"
                ))
            }
        })
        .transpose()
}

/// A claim or group name: 1 to 255 characters without a control character.
fn claim_text(table: &toml::Table, key: &str, label: &str) -> Result<Option<String>, ConfigError> {
    let Some(value) = text(table, key, label)? else {
        return Ok(None);
    };
    if (1..=255).contains(&value.chars().count()) && !value.chars().any(char::is_control) {
        Ok(Some(value))
    } else {
        fail(format!(
            "{label}: {key} must be 1 to 255 characters without control characters"
        ))
    }
}

/// The scopes: RFC 6749 scope tokens, `openid` put first when missing, `email` added with an
/// e-mail domain; `["openid"]` when the file names none.
fn scopes(table: &toml::Table, label: &str, with_email: bool) -> Result<Vec<String>, ConfigError> {
    let mut scopes: Vec<String> = match table.get("scopes") {
        None => Vec::new(),
        Some(toml::Value::Array(items)) => {
            let mut out = Vec::new();
            for item in items {
                let Some(scope) = item.as_str() else {
                    return fail(format!("{label}: scopes must be a list of texts"));
                };
                let token = !scope.is_empty()
                    && scope.bytes().all(|b| {
                        b == 0x21 || (0x23..=0x5b).contains(&b) || (0x5d..=0x7e).contains(&b)
                    });
                if !token {
                    return fail(format!("{label}: `{scope}` is not a scope name"));
                }
                if !out.iter().any(|s| s == scope) {
                    out.push(scope.to_owned());
                }
            }
            out
        }
        Some(_) => return fail(format!("{label}: scopes must be a list of texts")),
    };
    if !scopes.iter().any(|s| s == "openid") {
        scopes.insert(0, "openid".to_owned());
    }
    if with_email && !scopes.iter().any(|s| s == "email") {
        scopes.push("email".to_owned());
    }
    Ok(scopes)
}

/// The issuer's rule: `https`, or `http` for a loopback host; no query or fragment; at most 512
/// bytes; kept as written.
fn issuer_ok(issuer: &str) -> Result<(), String> {
    if issuer.len() > ISSUER_MAX || issuer.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(format!(
            "issuer must be at most {ISSUER_MAX} bytes without spaces or control characters"
        ));
    }
    let (https, rest) = if let Some(rest) = issuer.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = issuer.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err("issuer must be https (http only for localhost)".to_owned());
    };
    if rest.contains(['?', '#']) {
        return Err("issuer must have no query and no fragment".to_owned());
    }
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(inner) => inner
            .split(']')
            .next()
            .map(|ip| format!("[{ip}]"))
            .unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default().to_owned(),
    };
    if host.is_empty() || authority.contains('@') {
        return Err("issuer must be an https address with a host".to_owned());
    }
    if !https && !curvyo_sync_core::is_loopback_host(&host) {
        return Err("issuer must be https (http only for localhost)".to_owned());
    }
    Ok(())
}

/// The secret file's content without one trailing `\n` or `\r\n`, 1 to 4,096 bytes.
fn read_secret_file(path: &str, label: &str) -> Result<ClientSecret, ConfigError> {
    let bytes = std::fs::read(Path::new(path)).map_err(|e| {
        let why = match e.kind() {
            ErrorKind::PermissionDenied => "permission denied".to_owned(),
            ErrorKind::NotFound => "no such file".to_owned(),
            other => other.to_string().to_lowercase(),
        };
        ConfigError::Accounts(format!(
            "{label}: cannot read client_secret_file {path} ({why})"
        ))
    })?;
    let bytes = bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .unwrap_or(&bytes);
    if bytes.is_empty() || bytes.len() > SECRET_MAX {
        return fail(format!(
            "{label}: client_secret_file {path} must hold 1 to {SECRET_MAX} bytes"
        ));
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(ClientSecret(text.to_owned())),
        Err(_) => fail(format!("{label}: client_secret_file {path} is not text")),
    }
}

fn admin(
    table: &toml::Table,
    n: usize,
    providers: &[OidcProvider],
) -> Result<AdminName, ConfigError> {
    let entry = format!("[[admin]] entry {n}");
    only_known(table, ADMIN_KEYS, &entry)?;
    let named = required(table, "provider", &entry)?;
    let Some(provider) = providers.iter().find(|p| p.id.as_str() == named) else {
        return fail(format!(
            "[[admin]] names provider \"{named}\", which no [[oidc]] entry defines"
        ));
    };
    let label = format!("[[admin]] {named}");
    match (
        text(table, "subject", &label)?,
        text(table, "group", &label)?,
    ) {
        (Some(subject), None) => {
            let ok = (1..=255).contains(&subject.chars().count())
                && !subject.chars().any(char::is_control);
            if !ok {
                return fail(format!(
                    "{label}: subject must be 1 to 255 characters without control characters"
                ));
            }
            Ok(AdminName::Subject {
                provider: provider.id.clone(),
                subject,
            })
        }
        (None, Some(group)) => {
            if provider.group_claim.is_none() {
                return fail(format!(
                    "{label}: a group entry needs group_claim in the [[oidc]] entry"
                ));
            }
            let ok =
                (1..=255).contains(&group.chars().count()) && !group.chars().any(char::is_control);
            if !ok {
                return fail(format!(
                    "{label}: group must be 1 to 255 characters without control characters"
                ));
            }
            Ok(AdminName::Group {
                provider: provider.id.clone(),
                group,
            })
        }
        _ => fail(format!("{label}: give exactly one of subject or group")),
    }
}

#[cfg(test)]
#[path = "config_accounts_tests.rs"]
mod tests;
