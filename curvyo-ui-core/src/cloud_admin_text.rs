//! The words of the cloud admin page at `/#admin` (`specs/yccg-cloud/ux-notes.md` 15.7 to 15.10,
//! 15.12): headings, column names, the sentences of Disable, Delete and Require login, the
//! refusals and the dates and sizes of the tables. The frontend only wires them.

use crate::cloud_access_text::day_text;
use crate::cloud_storage_text::size_text;

/// The page's heading and landmark name.
pub const ADMIN_TITLE: &str = "Curvyo cloud admin";
/// The text link back to the editor.
pub const BACK_TO_CURVYO: &str = "Back to Curvyo";
/// The accounts section.
pub const ACCOUNTS: &str = "Accounts";
/// The accounts filter's name.
pub const FIND_ACCOUNT: &str = "Find account";
/// The refused sign-ins section.
pub const SIGN_IN_REQUESTS: &str = "Sign-in requests";
/// The settings section.
pub const LOGIN_AND_QUOTAS: &str = "Login and quotas";
/// The read-only section.
pub const PROVIDERS_AND_ADMINS: &str = "Providers and admins";
/// The tooltip of that section's heading.
pub const PROVIDERS_TOOLTIP: &str = "Set in the configuration file on the server.";
/// The providers table's name.
pub const PROVIDERS: &str = "Providers";
/// The admins table's name.
pub const ADMINS: &str = "Admins";

/// Column of the accounts and providers tables.
pub const NAME: &str = "Name";
/// Column: the provider's name.
pub const PROVIDER: &str = "Provider";
/// Column: the day of the first sign-in.
pub const CREATED: &str = "Created";
/// Column: the day of the latest sign-in.
pub const LAST_SIGN_IN: &str = "Last sign-in";
/// Column: linked rooms.
pub const ROOMS: &str = "Rooms";
/// Column: bytes of the linked rooms.
pub const STORED: &str = "Stored";
/// Column and field: the account's quota.
pub const QUOTA: &str = "Quota";
/// Column: the account's state.
pub const STATE: &str = "State";
/// Room table column: the room's short id.
pub const ROOM: &str = "Room";
/// Room table column: bytes.
pub const SIZE: &str = "Size";
/// Room table column: the day of the latest write.
pub const LAST_WRITE: &str = "Last write";
/// Room table column: keyring members.
pub const MEMBERS: &str = "Members";
/// Room table column: connections now.
pub const ONLINE: &str = "Online";
/// Room table column: the other accounts that share a member.
pub const ALSO_USED_BY: &str = "Also used by";
/// Room table column of a connector's room (`specs/yccg-cloud` ux-notes 23.1, criterion 87).
pub const CONNECTOR: &str = "Connector";
/// Requests column: when.
pub const TIME: &str = "Time";
/// Requests column: what the person reads to the admin.
pub const REFERENCE: &str = "Reference";
/// Requests column: why it was refused.
pub const NAME_REASON: &str = "Reason";
/// Providers column: the provider's id.
pub const ID: &str = "Id";
/// Providers column: the provider's issuer address.
pub const ISSUER: &str = "Issuer";
/// Providers column: the sign-in filters.
pub const FILTERS: &str = "Filters";
/// Admins column: a subject or a group.
pub const ADMIN_NAMED: &str = "Named";

/// The state word of a disabled account.
pub const DISABLED: &str = "Disabled";
/// The state word of an admin account.
pub const ADMIN: &str = "Admin";
/// No quota.
pub const NONE: &str = "None";
/// A provider that answered discovery.
pub const READY: &str = "Ready";
/// A provider that did not.
pub const CANNOT_BE_REACHED: &str = "Cannot be reached";
/// No filter on a provider, and no room of an account in a cell.
pub const DASH: &str = "-";

/// The destructive outline button that disables.
pub const DISABLE: &str = "Disable";
/// The outline button that enables.
pub const ENABLE: &str = "Enable";
/// The destructive button that deletes.
pub const DELETE: &str = "Delete";
/// The act on a refused sign-in.
pub const ALLOW: &str = "Allow";
/// The state word of an allowed sign-in.
pub const ALLOWED: &str = "Allowed";
/// The confirm's other button.
pub const CANCEL: &str = "Cancel";
/// The hidden status while Disable runs.
pub const DISABLING: &str = "Disabling...";
/// The hidden status while Delete runs.
pub const DELETING: &str = "Deleting...";
/// The hidden status while the confirm of Require login counts the rooms.
pub const COUNTING_ROOMS: &str = "Counting rooms...";
/// The label of the login switch and its confirm's name.
pub const LOGIN_REQUIRED: &str = "Login required";
/// The confirm's action.
pub const REQUIRE_LOGIN: &str = "Require login";
/// The grace field of the confirm.
pub const GRACE_PERIOD: &str = "Grace period";
/// The unit of that field.
pub const DAYS: &str = "days";
/// The label of the grace row while the grace runs.
pub const GRACE_ENDS: &str = "Grace period ends";
/// The label once it ended.
pub const GRACE_ENDED: &str = "Grace period ended";
/// The switch for accounts made at the first sign-in.
pub const CREATE_ON_FIRST_LOGIN: &str = "Create accounts at first sign-in";
/// Its tooltip.
pub const CREATE_TOOLTIP: &str =
    "The e-mail domain and group filters of each provider still apply.";
/// The room quota field.
pub const ROOM_QUOTA: &str = "Room quota";
/// The total quota field.
pub const TOTAL_QUOTA: &str = "Total quota";
/// The unit of the quota fields.
pub const GB: &str = "GB";

/// The page of an admin whose rights are older than 12 hours (criterion 25).
pub const ADMIN_FRESH_SIGN_IN: &str = "Admin functions need a sign-in from the last 12 hours.";
/// An admin call answered 404 while the page was open.
pub const ADMIN_RIGHTS_ENDED: &str = "Your admin rights ended. Sign in again.";
/// The empty list of refused sign-ins.
pub const NO_REFUSED_SIGN_INS: &str = "No refused sign-ins in the last 24 hours.";
/// The reason of the greyed Allow when the cloud holds as many accounts as it may.
pub const ACCOUNT_LIMIT_REASON: &str = "The cloud holds 10,000 accounts. Delete one first.";
/// The reason of the greyed Allow for a refusal that a provider filter made.
pub const FILTER_REASON: &str =
    "A filter in the configuration file refused it. Allow does not override it.";
/// The reason of the greyed Disable and Delete on the admin's own row (Proposal, for the UX
/// engineer).
pub const OWN_ACCOUNT_REASON: &str =
    "This is your own account. Delete it with Delete my account in the Share tab.";
/// The State word of an account whose deletion began and did not finish (b2b UX review S4;
/// Proposal): it offers only Delete again.
pub const DELETING_WORD: &str = "Deleting";
/// A quota field that is no number.
pub const ENTER_A_SIZE: &str = "Enter a size in GB.";
/// A quota under the 1,000,000-byte floor.
pub const SIZE_TOO_SMALL: &str = "Must be at least 0.001 GB.";
/// A grace end that is no day.
pub const ENTER_A_DATE: &str = "Enter a date as 2027-01-13.";
/// A grace end before today.
pub const DATE_IN_THE_PAST: &str = "Must be today or later.";
/// A grace period outside 0 to 365 days.
pub const ENTER_DAYS: &str = "Enter 0 to 365 days.";
/// `no-provider`: login cannot be turned on.
pub const NO_PROVIDER: &str = "Configure an OpenID provider first.";
/// `no-https`: login cannot be turned on.
pub const NO_HTTPS: &str = "Sign-in needs an https public_url.";
/// The server could not store an admin act.
pub const STORE_FAILED: &str = "Could not save: the cloud could not save it. Try again.";
/// A refusal that is none of the known words.
pub const FAILED: &str = "The cloud could not do that. Try again.";
/// The account the page names is gone (an admin of another tab deleted it).
pub const UNKNOWN_ACCOUNT: &str = "This account no longer exists.";

/// "1 account", "12 accounts": the section heading's tooltip.
#[must_use]
pub fn accounts_tooltip(n: u64) -> String {
    if n == 1 {
        "1 account".to_owned()
    } else {
        format!("{n} accounts")
    }
}

/// "1 room", "3 rooms".
fn rooms_count(n: u64) -> String {
    if n == 1 {
        "1 room".to_owned()
    } else {
        format!("{n} rooms")
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// "13 Dec 2026" for the `YYYY-MM-DD` day the cloud names; the text itself when it is none.
#[must_use]
pub fn iso_day_text(day: &str) -> String {
    let mut parts = day.split('-');
    let (Some(year), Some(month), Some(date), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return day.to_owned();
    };
    let (Ok(year), Ok(month), Ok(date)) = (
        year.parse::<u32>(),
        month.parse::<usize>(),
        date.parse::<u32>(),
    ) else {
        return day.to_owned();
    };
    match MONTHS.get(month.wrapping_sub(1)) {
        Some(name) if year.to_string().len() == 4 && (1..=31).contains(&date) => {
            format!("{date} {name} {year}")
        }
        _ => day.to_owned(),
    }
}

/// A connector room's Connector cell: "online since 13 Dec 14:32" (UTC) or "offline", the words
/// of `curvyo-sync-server admin rooms` (ux-notes 23.1).
#[must_use]
pub fn connector_seen_text(online_since: Option<u64>) -> String {
    online_since.map_or_else(
        || "offline".to_owned(),
        |at| format!("online since {}", request_time_text(at)),
    )
}

/// "13 Dec 14:32" (UTC) for Unix seconds (a refused sign-in's time, a connector's online since).
#[must_use]
pub fn request_time_text(unix_seconds: u64) -> String {
    let day = day_text(unix_seconds);
    let short: Vec<&str> = day.split(' ').take(2).collect();
    let minutes = unix_seconds % 86_400 / 60;
    format!(
        "{} {:02}:{:02}",
        short.join(" "),
        minutes / 60,
        minutes % 60
    )
}

/// "5 GB" or "None".
#[must_use]
pub fn quota_text(quota: Option<u64>) -> String {
    quota.map_or_else(|| NONE.to_owned(), size_text)
}

/// "1.2 GB": the bytes a table shows.
#[must_use]
pub fn bytes_text(bytes: u64) -> String {
    size_text(bytes)
}

/// The first 8 hex digits of a room's id.
#[must_use]
pub fn room_short(id: &str) -> String {
    id.chars().take(8).collect()
}

/// "marc, details": the name of an account row's disclosure button.
#[must_use]
pub fn details_name(name: &str) -> String {
    format!("{name}, details")
}

/// "Rooms of marc": the caption of the room table.
#[must_use]
pub fn rooms_caption(name: &str) -> String {
    format!("Rooms of {name}")
}

/// "Allow marc, reference K7QD": the name of an Allow button.
#[must_use]
pub fn allow_name(name: &str, reference: &str) -> String {
    format!("Allow {name}, reference {reference}")
}

/// The line under a Disable that got no answer.
#[must_use]
pub fn disable_failed(name: &str) -> String {
    format!("Could not disable {name}: the server did not answer in time.")
}

/// The line under a Delete that the cloud could not finish (b2b UX review S5; Proposal).
#[must_use]
pub fn delete_failed(name: &str) -> String {
    format!("Could not delete {name}: the cloud could not save it. Try again.")
}

/// "Type marc to delete": the label of the typed-name field.
#[must_use]
pub fn type_to_delete(name: &str) -> String {
    format!("Type {name} to delete")
}

/// "Type marc to delete.": the reason of the greyed Delete.
#[must_use]
pub fn type_to_delete_reason(name: &str) -> String {
    format!("Type {name} to delete.")
}

/// The sentence of Disable, before its room table.
#[must_use]
pub fn disable_confirm(name: &str, rooms: u64) -> String {
    match rooms {
        0 => format!("Disable {name}? Their sessions end within a minute."),
        1 => format!(
            "Disable {name}? Their sessions end and this room closes within a minute, for {name}'s devices and for everyone else in it. Nothing is deleted; Enable opens it again."
        ),
        n => format!(
            "Disable {name}? Their sessions end and these {n} rooms close within a minute, for {name}'s devices and for everyone else in them. Nothing is deleted; Enable opens them again."
        ),
    }
}

/// The sentence of the admin's Delete, before its room table.
#[must_use]
pub fn delete_confirm(name: &str, rooms: u64, bytes: u64) -> String {
    if rooms == 0 {
        return format!("Delete {name} from this cloud? This cannot be undone.");
    }
    let (their, them, it) = if rooms == 1 {
        ("their room".to_owned(), "The room is", "it")
    } else {
        (format!("their {rooms} rooms"), "The rooms are", "them")
    };
    format!(
        "Delete {name} and {their} ({}) from this cloud? {them} deleted for {name}'s devices and for everyone else in {it}; {name}'s key backups on this cloud go too. Every device keeps its copy as local files. This cannot be undone.",
        size_text(bytes)
    )
}

/// The cell "Also used by": at most three names, then "and 4 more", then "n members without an
/// account"; "-" when nothing is shared.
#[must_use]
pub fn also_used_by(names: &[String], without_account: u64) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !names.is_empty() {
        let shown = names[..names.len().min(3)].join(", ");
        let more = names.len().saturating_sub(3);
        parts.push(if more == 0 {
            shown
        } else {
            format!("{shown} and {more} more")
        });
    }
    match without_account {
        0 => {}
        1 => parts.push("1 member without an account".to_owned()),
        n => parts.push(format!("{n} members without an account")),
    }
    if parts.is_empty() {
        DASH.to_owned()
    } else {
        parts.join(", ")
    }
}

/// The summary row of a room table that lists the 10 largest: "and 14 more rooms, 3.1 GB".
#[must_use]
pub fn more_rooms(n: u64, bytes: u64) -> String {
    let rooms = if n == 1 { "room" } else { "rooms" };
    format!("and {n} more {rooms}, {}", size_text(bytes))
}

/// The sentence of the Require login confirm (ux-notes 15.10): `unlinked` of `total` rooms have
/// no account, `grace_days` is the grace the field holds (0: refused at once).
#[must_use]
pub fn require_login_confirm(unlinked: u64, total: u64, grace_days: u16) -> String {
    const CREATE: &str =
        "From now on only a signed-in account and the devices linked to it can create a room.";
    if unlinked == 0 {
        return format!("Require a login on this cloud? Every room has an account. {CREATE}");
    }
    let have = if unlinked == 1 { "has" } else { "have" };
    let then = match (unlinked == 1, grace_days == 0) {
        (false, true) => {
            "This cloud refuses them at once until an account links them; their data stays."
        }
        (false, false) => {
            "They keep syncing for the grace period, then this cloud refuses them until an account links them; their data stays."
        }
        (true, true) => "This cloud refuses it at once until an account links it; its data stays.",
        (true, false) => {
            "It keeps syncing for the grace period, then this cloud refuses it until an account links it; its data stays."
        }
    };
    format!(
        "Require a login on this cloud? {unlinked} of {total} rooms {have} no account. {then} {CREATE}"
    )
}

/// The tooltip and description of the grace row: "12 rooms without an account".
#[must_use]
pub fn grace_tooltip(unlinked: u64) -> String {
    format!("{} without an account", rooms_count(unlinked))
}

/// The tooltip of the Login required switch: the effective setting in words. `end` is the Unix
/// second the grace ends, `ended` whether it has.
#[must_use]
pub fn login_tooltip(required: bool, end: Option<u64>, ended: bool) -> String {
    match (required, end) {
        (false, _) => "Rooms can be made without an account.".to_owned(),
        (true, Some(end)) if ended => {
            format!(
                "Rooms without an account are refused since {}.",
                day_text(end)
            )
        }
        (true, Some(end)) => format!("Rooms without an account need one from {}.", day_text(end)),
        (true, None) => "Rooms without an account are refused.".to_owned(),
    }
}

/// The admin's filter line of a provider: "e-mail domain example.org", "group curvyo-users", or
/// "-" when it has none.
#[must_use]
pub fn filters_text(email_domain: Option<&str>, group: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(domain) = email_domain {
        parts.push(format!("e-mail domain {domain}"));
    }
    if let Some(group) = group {
        parts.push(format!("group {group}"));
    }
    if parts.is_empty() {
        DASH.to_owned()
    } else {
        parts.join(", ")
    }
}

/// The cell of an admin table: "Subject 3f1c9e2a-...".
#[must_use]
pub fn admin_subject(subject: &str) -> String {
    format!("Subject {}", middle_cut(subject, 16))
}

/// The cell of an admin table: "Group curvyo-admins".
#[must_use]
pub fn admin_group(group: &str) -> String {
    format!("Group {group}")
}

/// `text` cut in the middle with an ellipsis when it is longer than `max` characters.
#[must_use]
pub fn middle_cut(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_owned();
    }
    let head = max / 2;
    let tail = max - head;
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{start}...{end}")
}

/// The word of a refused sign-in's reason.
#[must_use]
pub fn reason_text(word: &str) -> &'static str {
    match word {
        "email-domain" => "E-mail domain",
        "group" => "Group",
        "disabled" => DISABLED,
        "full" => "Account limit",
        _ => "No account",
    }
}

#[cfg(test)]
#[path = "cloud_admin_text_tests.rs"]
mod tests;
