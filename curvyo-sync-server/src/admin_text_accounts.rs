//! The admin command's texts for accounts and sign-in (UX notes 14.7): the `accounts` and
//! `identities` tables and the lines about the login settings.

use std::fmt::Write as _;

use curvyo_account_core::{Effective, InstanceSettings, Login, LoginOff, SettingKey, UnixTime};

use crate::admin_text::{approximate, utc_minute};
use crate::admin_wire::{AccountRow, IdentityRow, LinkedBackup, LinkedRoom, RoomCounts};

/// The most characters of a name in a table; a longer one ends in `...`.
const NAME_SHOWN: usize = 24;

/// A provider-supplied text for the terminal: control characters print as `?`.
fn safe(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// `name` cut at [`NAME_SHOWN`] characters with `...`.
pub(crate) fn shown_name(name: &str) -> String {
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
    let sizes: Vec<String> = rows.iter().map(|r| approximate(r.bytes)).collect();
    let size = width("SIZE", sizes.iter().map(|s| s.chars().count()));
    let mut lines = vec![format!(
        "{:<32}  {:<provider$}  {:<name$}  {:<10}  {:<12}  {:<5}  SESSIONS  {:<8}  ROOMS  {:<size$}  QUOTA",
        "ACCOUNT", "PROVIDER", "NAME", "CREATED", "LAST SIGN-IN", "ADMIN", "STATE", "SIZE"
    )];
    for ((row, shown), bytes) in rows.iter().zip(&names).zip(&sizes) {
        lines.push(format!(
            "{:<32}  {:<provider$}  {shown:<name$}  {:<10}  {:<12}  {:<5}  {:>8}  {:<8}  {:>5}  {bytes:<size$}  {}",
            row.account,
            row.provider,
            row.created,
            row.last_sign_in,
            if row.admin { "yes" } else { "-" },
            row.sessions,
            state_text(&row.status),
            row.rooms,
            row.quota
                .map_or_else(|| "none".to_owned(), crate::admin_text::exact)
        ));
    }
    lines.join("\n")
}

/// The STATE column: `-` for an enabled account.
fn state_text(status: &str) -> &str {
    match status {
        "enabled" | "" => "-",
        other => other,
    }
}

/// The words of the REASON column.
fn reason_text(word: &str) -> &str {
    match word {
        "disabled" => "disabled account",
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

/// What happens to rooms without an account, as the settings stand at `now` (Unix seconds).
fn grace_phrase(settings: &InstanceSettings, now: u64) -> String {
    let end = settings.grace_end.map_or(0, |end| end.0);
    let date = UnixTime(end).day();
    if now < end {
        format!("rooms without an account sync until {date}")
    } else {
        format!("rooms without an account are refused since {date}")
    }
}

/// The login line of `admin settings`: the stored value, with the login in force in brackets when
/// it differs, and for `required` what happens to rooms without an account.
pub(crate) fn login_line(settings: &InstanceSettings, effective: Effective, now: u64) -> String {
    let stored = settings.login.word();
    match effective.off_because {
        None if settings.login == Login::Required => {
            format!("Login: required ({})", grace_phrase(settings, now))
        }
        None => format!("Login: {stored}"),
        Some(LoginOff::NoProvider) => {
            format!("Login: {stored} (off: no OpenID provider is configured)")
        }
        Some(LoginOff::NoHttps) => {
            format!("Login: {stored} (off: sign-in needs an https public_url)")
        }
    }
}

/// `1 day` or `14 days`.
fn days(n: u16) -> String {
    if n == 1 {
        "1 day".to_owned()
    } else {
        format!("{n} days")
    }
}

/// The grace period line of `admin settings`.
pub(crate) fn grace_line(settings: &InstanceSettings) -> String {
    format!("Grace period: {}", days(settings.grace_days))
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

/// What the answer to a settings change adds to the new settings.
#[derive(Debug, Default, Clone)]
pub(crate) struct Change {
    /// The providers that could not be read when login was turned on.
    pub(crate) unreachable: Vec<String>,
    /// The rooms, for `login required`.
    pub(crate) rooms: Option<RoomCounts>,
    /// Whether login was required before this change.
    pub(crate) was_required: bool,
    /// The command's clock, Unix seconds.
    pub(crate) now: u64,
}

/// The sentence about rooms without an account after `settings set login required`.
fn required_rooms(settings: &InstanceSettings, change: &Change) -> String {
    let Some(rooms) = change.rooms else {
        return String::new();
    };
    if rooms.unlinked == 0 {
        return " Every room has an account.".to_owned();
    }
    let end = settings.grace_end.map_or(0, |end| end.0);
    let head = format!(
        "{} of {} rooms have no account;",
        rooms.unlinked, rooms.total
    );
    if change.now < end {
        format!(
            " {head} they keep syncing until {} ({}), then they are refused until an account links \
             them. Their data stays.",
            UnixTime(end).day(),
            days(settings.grace_days)
        )
    } else {
        format!(" {head} they are refused now, until an account links them. Their data stays.")
    }
}

/// The answer to `settings set login`, `create_on_first_login`, `grace_days` and `grace_end`.
pub(crate) fn account_setting_now(
    key: SettingKey,
    settings: &InstanceSettings,
    change: &Change,
) -> String {
    match key {
        SettingKey::Login => {
            let mut text = format!("Login is now {}.", settings.login.word());
            match settings.login {
                Login::Required => text.push_str(&required_rooms(settings, change)),
                Login::Optional if change.was_required => {
                    text.push_str(" Rooms without an account sync again.");
                }
                Login::Off | Login::Optional => {}
            }
            let unreachable = &change.unreachable;
            if !unreachable.is_empty() {
                let (names, noun, pronoun, verb) = if unreachable.len() == 1 {
                    (unreachable[0].clone(), "provider", "it", "it answers")
                } else {
                    (unreachable.join(", "), "providers", "them", "they answer")
                };
                let _ = write!(
                    text,
                    " OpenID {noun} {names} cannot be reached yet; sign-in with {pronoun} fails \
                     until {verb}."
                );
            }
            text
        }
        SettingKey::GraceDays => format!(
            "The grace period is now {}. It starts when login becomes required.",
            days(settings.grace_days)
        ),
        SettingKey::GraceEnd => format!(
            "Rooms without an account sync until {}.",
            UnixTime(settings.grace_end.map_or(0, |end| end.0)).day()
        ),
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

/// The first 8 hex digits of an id.
fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// The answer to `admin disable`: what changed and the rooms the account now refuses.
pub(crate) fn disabled_text(
    changed: bool,
    account: &str,
    name: &str,
    rooms: &[LinkedRoom],
) -> String {
    if !changed {
        return "Already disabled.".to_owned();
    }
    let who = format!("{} ({})", shown_name(name), short(account));
    if rooms.is_empty() {
        return format!("Disabled {who}. Their sessions ended. No room is linked to this account.");
    }
    let mut lines = vec![format!(
        "Disabled {who}. Their sessions ended; these rooms are refused now:"
    )];
    lines.extend(rooms_table(rooms));
    lines.join("\n")
}

/// The header and a line per room of an account: ids cut to 8 hex digits, sizes, the last write
/// day, members, connections online, the names of the accounts that share a member and the
/// members no account lists.
pub(crate) fn rooms_table(rooms: &[LinkedRoom]) -> Vec<String> {
    let mut lines = vec![format!(
        "{:<8}  {:<7}  {:<10}  {:>7}  {:>6}  ALSO USED BY",
        "ROOM", "SIZE", "LAST WRITE", "MEMBERS", "ONLINE"
    )];
    for room in rooms {
        let last = if room.last_write == 0 {
            "-".to_owned()
        } else {
            UnixTime(room.last_write).day().to_string()
        };
        let mut also: Vec<String> = room.also_used_by.iter().map(|n| shown_name(n)).collect();
        if room.without_account > 0 {
            also.push(format!("{} without an account", room.without_account));
        }
        let also = if also.is_empty() {
            "-".to_owned()
        } else {
            also.join(", ")
        };
        lines.push(format!(
            "{:<8}  {:<7}  {last:<10}  {:>7}  {:>6}  {also}",
            short(&room.room),
            approximate(room.bytes),
            room.members,
            room.online
        ));
    }
    lines
}

/// The dry run of `admin delete-account`: the rooms, what would go and the command that deletes.
pub(crate) fn delete_dry_run(
    account: &str,
    name: &str,
    rooms: &[LinkedRoom],
    backups: &[LinkedBackup],
) -> String {
    let mut lines = if rooms.is_empty() {
        Vec::new()
    } else {
        rooms_table(rooms)
    };
    // The backup records are listed by id and size only; their content is sealed.
    lines.extend(backups.iter().map(|backup| {
        format!(
            "backup {}  {}",
            short(&backup.id),
            approximate(backup.bytes)
        )
    }));
    let who = shown_name(name);
    let mut what = match rooms {
        [] => who,
        [one] => format!("{who} and this room ({})", approximate(one.bytes)),
        many => format!(
            "{who} and these {} rooms ({})",
            many.len(),
            approximate(many.iter().map(|r| r.bytes).sum())
        ),
    };
    what.push_str(&backups_phrase(backups.len() as u64));
    lines.push(format!(
        "Nothing was deleted. To delete {what}, run: admin delete-account {} --confirm {account}",
        short(account)
    ));
    lines.join("\n")
}

/// What a count of backup records adds to a sentence: nothing, ` and 1 backup`, ` and n backups`.
fn backups_phrase(n: u64) -> String {
    match n {
        0 => String::new(),
        1 => " and 1 backup".to_owned(),
        n => format!(" and {n} backups"),
    }
}

/// The answer to `admin delete-account --confirm`: what was deleted, or what is left.
pub(crate) fn deleted_text(
    account: &str,
    name: &str,
    (rooms, bytes, backups, failed): (u64, u64, u64, u64),
) -> String {
    let who = format!("{} ({})", shown_name(name), short(account));
    let amount = |n: u64| {
        if n == 1 {
            "1 room".to_owned()
        } else {
            format!("{n} rooms")
        }
    };
    if failed > 0 {
        return format!(
            "Deleted {} ({}) of {who}, but {failed} left undone, so the account stays. Run the \
             command again.",
            amount(rooms),
            approximate(bytes)
        );
    }
    let backups = backups_phrase(backups);
    if rooms == 0 {
        return format!("Deleted {who}{backups}. No room was linked to it.");
    }
    format!(
        "Deleted {who} and {} ({}){backups}. Their devices are told when they connect.",
        amount(rooms),
        approximate(bytes)
    )
}

/// The answer to `admin allow`.
pub(crate) fn allowed_text(reference: &str, name: &str, provider: &str) -> String {
    format!(
        "Allowed {reference}: an account for {} ({provider}) was created. They sign in again.",
        shown_name(name)
    )
}

/// The answer to `admin enable`.
pub(crate) fn enabled_text(changed: bool, account: &str, name: &str) -> String {
    if changed {
        format!(
            "Enabled {} ({}). Their rooms are open again.",
            shown_name(name),
            short(account)
        )
    } else {
        "Not disabled.".to_owned()
    }
}

/// The answer to `admin quota`.
pub(crate) fn quota_text(name: &str, quota: Option<u64>) -> String {
    match quota {
        Some(bytes) => format!(
            "Quota of {} is now {}.",
            shown_name(name),
            crate::admin_text::exact(bytes)
        ),
        None => format!("{} has no quota now.", shown_name(name)),
    }
}

#[cfg(test)]
#[path = "admin_text_accounts_tests.rs"]
mod tests;
