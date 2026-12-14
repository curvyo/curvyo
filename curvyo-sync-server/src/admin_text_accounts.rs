//! The admin command's texts for accounts and sign-in (UX notes 14.7): the `accounts` and
//! `identities` tables and the lines about the login settings.

use curvyo_account_core::{Effective, InstanceSettings, Login, LoginOff, SettingKey};

use crate::admin_text::utc_minute;
use crate::admin_wire::{AccountRow, IdentityRow};

/// The most characters of a name in a table; a longer one ends in `...`.
const NAME_SHOWN: usize = 24;

/// A provider-supplied text for the terminal: control characters print as `?`.
fn safe(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// `name` cut at [`NAME_SHOWN`] characters with `...`.
fn shown_name(name: &str) -> String {
    let name = safe(name);
    if name.chars().count() > NAME_SHOWN {
        let cut: String = name.chars().take(NAME_SHOWN - 3).collect();
        format!("{cut}...")
    } else {
        name
    }
}

/// The width of a column: its header or its longest cell.
fn width(header: &str, cells: impl Iterator<Item = usize>) -> usize {
    cells.fold(header.chars().count(), usize::max)
}

/// The `accounts` table: one line per account, by creation day.
pub(crate) fn accounts_table(rows: &[AccountRow]) -> String {
    if rows.is_empty() {
        return "No accounts yet.".to_owned();
    }
    let names: Vec<String> = rows.iter().map(|r| shown_name(&r.name)).collect();
    let provider = width("PROVIDER", rows.iter().map(|r| r.provider.chars().count()));
    let name = width("NAME", names.iter().map(|n| n.chars().count()));
    let mut lines = vec![format!(
        "{:<32}  {:<provider$}  {:<name$}  {:<10}  {:<12}  {:<5}  SESSIONS",
        "ACCOUNT", "PROVIDER", "NAME", "CREATED", "LAST SIGN-IN", "ADMIN"
    )];
    for (row, shown) in rows.iter().zip(&names) {
        lines.push(format!(
            "{:<32}  {:<provider$}  {shown:<name$}  {:<10}  {:<12}  {:<5}  {:>8}",
            row.account,
            row.provider,
            row.created,
            row.last_sign_in,
            if row.admin { "yes" } else { "-" },
            row.sessions
        ));
    }
    lines.join("\n")
}

/// The words of the REASON column (`disabled` comes with slice b2).
fn reason_text(word: &str) -> &str {
    match word {
        "no-account" => "no account",
        "email-domain" => "e-mail domain",
        "group" => "group",
        "full" => "account limit",
        other => other,
    }
}

/// The `identities` table, or why it is empty. `now` is the command's clock.
pub(crate) fn identities_text(
    login: Login,
    started: u64,
    rows: &[IdentityRow],
    now: u64,
) -> String {
    if login == Login::Off {
        return "Login is off: nobody signs in, so no sign-in is refused.".to_owned();
    }
    if rows.is_empty() {
        return if now.saturating_sub(started) < 86_400 {
            format!(
                "No refused sign-ins since the server started at {}.",
                utc_minute(started)
            )
        } else {
            "No refused sign-ins in the last 24 hours.".to_owned()
        };
    }
    let names: Vec<String> = rows.iter().map(|r| shown_name(&r.name)).collect();
    let provider = width("PROVIDER", rows.iter().map(|r| r.provider.chars().count()));
    let reason = width(
        "REASON",
        rows.iter().map(|r| reason_text(&r.reason).chars().count()),
    );
    let name = width("NAME", names.iter().map(|n| n.chars().count()));
    let mut lines = vec![format!(
        "{:<16}  {:<provider$}  {:<4}  {:<reason$}  {:<name$}  SUBJECT",
        "TIME", "PROVIDER", "REF", "REASON", "NAME"
    )];
    for (row, shown) in rows.iter().zip(&names) {
        lines.push(format!(
            "{:<16}  {:<provider$}  {:<4}  {:<reason$}  {shown:<name$}  {}",
            utc_minute(row.time),
            row.provider,
            row.reference,
            reason_text(&row.reason),
            safe(&row.subject)
        ));
    }
    if rows.iter().any(|r| r.reason == "full") {
        // The 10,000-account limit (ux-notes 14.7, accepted at the b1 review).
        lines.push(
            "An account limit means the cloud holds 10,000 accounts, the most it keeps; nobody new \
             can sign in."
                .to_owned(),
        );
    }
    lines.join("\n")
}

/// The login line of `admin settings`: the stored value, with the login in force in brackets when
/// it differs.
pub(crate) fn login_line(settings: &InstanceSettings, effective: Effective) -> String {
    let stored = settings.login.word();
    match effective.off_because {
        None => format!("Login: {stored}"),
        Some(LoginOff::NoProvider) => {
            format!("Login: {stored} (off: no OpenID provider is configured)")
        }
        Some(LoginOff::NoHttps) => {
            format!("Login: {stored} (off: sign-in needs an https public_url)")
        }
    }
}

/// The line for the first-login setting in `admin settings` (ux-notes 14.7).
pub(crate) fn creation_line(settings: &InstanceSettings) -> String {
    format!(
        "Accounts at first sign-in: {}",
        if settings.create_on_first_login {
            "created"
        } else {
            "not created"
        }
    )
}

/// The answer to `settings set login` and `settings set create_on_first_login`; `unreachable`
/// names the providers that could not be read when login was turned on.
pub(crate) fn account_setting_now(
    key: SettingKey,
    settings: &InstanceSettings,
    unreachable: &[String],
) -> String {
    match key {
        SettingKey::Login if !unreachable.is_empty() => {
            let (names, noun, pronoun, verb) = if unreachable.len() == 1 {
                (unreachable[0].clone(), "provider", "it", "it answers")
            } else {
                (unreachable.join(", "), "providers", "them", "they answer")
            };
            format!(
                "Login is now {}. OpenID {noun} {names} cannot be reached yet; sign-in with {pronoun} \
                 fails until {verb}.",
                settings.login.word()
            )
        }
        SettingKey::Login => format!("Login is now {}.", settings.login.word()),
        // The texts of this setting are ux-notes 14.7 (accepted at the b1 review).
        SettingKey::CreateOnFirstLogin if settings.create_on_first_login => {
            "New accounts are now created at the first sign-in. The e-mail domain and group \
             filters of each provider still apply."
                .to_owned()
        }
        SettingKey::CreateOnFirstLogin => {
            "New accounts are no longer created at the first sign-in. Only people named in an \
             [[admin]] entry get a new account."
                .to_owned()
        }
        SettingKey::RoomQuota | SettingKey::TotalQuota => String::new(),
    }
}

#[cfg(test)]
#[path = "admin_text_accounts_tests.rs"]
mod tests;
