//! The words of a cloud that refuses a device or warns it (`specs/yccg-cloud/ux-notes.md` 15.3
//! to 15.5, 15.12): the state words, the access lines of My devices and of a workspace, and the
//! grace line. The frontend only wires them.

use crate::cloud_storage_text::changes_waiting;

/// The state word of a device the cloud asks to sign in.
pub const LOGIN_REQUIRED_WORD: &str = "Login required";
/// The state word of a device whose account the cloud admin disabled.
pub const ACCOUNT_DISABLED_WORD: &str = "Account disabled";
/// The state word of a browser whose sign-in ended while the cloud requires it.
pub const SIGN_IN_AGAIN_WORD: &str = "Sign in again";
/// The state word of an app that is older than the cloud.
pub const NEEDS_NEWER_WORD: &str = "Needs a newer Curvyo";
/// The line of an app that is older than the cloud (criterion 41).
pub const NEEDS_NEWER_CURVYO: &str =
    "This cloud requires a newer Curvyo. Update this app. Your work stays on this device.";
/// The alert of My devices when the cloud deleted the device group's own room, with its account
/// or with the account's old cloud space: one text true for both (`ux-notes.md` 7.5, 17.9 U5;
/// Proposal). Every device keeps its work.
pub const GROUP_DELETED_ALERT: &str =
    "The cloud space of your devices was deleted. Every device keeps its work as local files.";
/// The same alert on a browser: the sentence about local files is true of a desktop only, a
/// browser keeps no work as files it can reach (`ux-notes.md` 17.9 U5, UX review b4b M4).
pub const GROUP_DELETED_BROWSER_ALERT: &str = "The cloud space of your devices was deleted.";

/// The alert of My devices for a deleted group on `desktop` or in a browser.
#[must_use]
pub const fn group_deleted_alert(desktop: bool) -> &'static str {
    if desktop {
        GROUP_DELETED_ALERT
    } else {
        GROUP_DELETED_BROWSER_ALERT
    }
}

/// The reason of a control that makes a new room once the cloud refused one.
pub const REQUIRES_LOGIN_REASON: &str = "This cloud requires a login.";

/// What the cloud said to a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// The cloud requires a login and the device has no owner.
    LoginRequired,
    /// The account of the device is disabled.
    AccountDisabled,
    /// The cloud's protocol is newer than this app's.
    NeedsNewer,
}

/// Who the refused device is: it decides which words and which way out the lines name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// A browser that is signed out or never signed in.
    Browser,
    /// A browser whose session ended (criterion 42).
    SessionEnded,
    /// The desktop app, which cannot sign in.
    Desktop,
}

impl Who {
    /// Reads the host's word: `desktop`, `ended`, else `browser`.
    #[must_use]
    pub fn from_word(word: &str) -> Self {
        match word {
            "desktop" => Self::Desktop,
            "ended" => Self::SessionEnded,
            _ => Self::Browser,
        }
    }
}

impl Access {
    /// The word the host reads, and `from_word` takes back.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::LoginRequired => "login-required",
            Self::AccountDisabled => "account-disabled",
            Self::NeedsNewer => "needs-newer",
        }
    }

    /// The state word of the short slots.
    #[must_use]
    pub fn word(self, who: Who) -> &'static str {
        match (self, who) {
            (Self::LoginRequired, Who::SessionEnded) => SIGN_IN_AGAIN_WORD,
            (Self::LoginRequired, _) => LOGIN_REQUIRED_WORD,
            (Self::AccountDisabled, _) => ACCOUNT_DISABLED_WORD,
            (Self::NeedsNewer, _) => NEEDS_NEWER_WORD,
        }
    }
}

/// The state word with the changes that wait: "Login required, 3 changes waiting".
#[must_use]
pub fn state_text(access: Access, who: Who, waiting: usize) -> String {
    let word = access.word(who);
    match waiting {
        0 => word.to_owned(),
        n => format!("{word}, {}", changes_waiting(n)),
    }
}

/// The `AlertLine` of a room kind (`room` is the workspace's name, `None` the device group's
/// room). Empty where the table of 15.4 has no line.
#[must_use]
pub fn access_line(access: Access, who: Who, room: Option<&str>) -> String {
    match access {
        Access::LoginRequired => login_required_line(who, room),
        Access::AccountDisabled => account_disabled(room),
        Access::NeedsNewer => {
            if room.is_none() {
                NEEDS_NEWER_CURVYO.to_owned()
            } else {
                String::new()
            }
        }
    }
}

fn login_required_line(who: Who, room: Option<&str>) -> String {
    match who {
        Who::SessionEnded => crate::account_text::SESSION_ENDED_SYNC.to_owned(),
        Who::Browser => login_required_browser(room),
        Who::Desktop => login_required_desktop(room),
    }
}

/// A signed-out browser's line: the group's, or the workspace `room`'s.
#[must_use]
pub fn login_required_browser(room: Option<&str>) -> String {
    match room {
        None => {
            "This cloud requires a login. Sign in to keep syncing. Your work stays on this device."
                .to_owned()
        }
        Some(name) => format!(
            "This cloud requires a login. Sign in to keep syncing {name}. Your work stays on this device."
        ),
    }
}

/// The group's line in a page on another site than the cloud's (the Pages demo, criterion 59 d,
/// `ux-notes.md` 21.6): it cannot sign in, so the line never says "Sign in".
#[must_use]
pub fn login_required_other_site(cloud: &str) -> String {
    format!(
        "This cloud requires a login. Link your devices to your account at {cloud}. Your work stays on this device."
    )
}

/// The desktop's line: the group's carries the way out (sign in to this cloud, Link).
#[must_use]
pub fn login_required_desktop(room: Option<&str>) -> String {
    match room {
        None => "This cloud requires a login. Sign in to this cloud and choose Link to my account. Your work stays on this device."
            .to_owned(),
        Some(name) => format!(
            "This cloud requires a login to keep syncing {name}. Your work stays on this device."
        ),
    }
}

/// The line of a disabled account: the group's, or the workspace `room`'s (the device cannot
/// tell whose account it is, so it never names one).
#[must_use]
pub fn account_disabled(room: Option<&str>) -> String {
    match room {
        None => "The cloud admin disabled the account your devices belong to. Your work stays on this device. Ask your cloud admin."
            .to_owned(),
        Some(name) => format!(
            "{name} is closed on this cloud: the account it belongs to is disabled. Your copy stays here."
        ),
    }
}

/// The grace line of My devices on a device without an owner (ux-notes 15.3): `end` is the first
/// second the cloud refuses it.
#[must_use]
pub fn grace_devices_line(end: u64) -> String {
    format!(
        "Your devices need an account on this cloud from {}. Sign in and choose Link to my account.",
        day_text(end)
    )
}

/// The alert under a control that makes a new room, after the cloud refused one.
pub const REQUIRES_LOGIN_TO_ADD: &str = "This cloud requires a login to add rooms. Sign in to this cloud. Your work stays on this device.";

/// "13 Jan 2027": the UTC day of `unix_seconds`.
#[must_use]
pub fn day_text(unix_seconds: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = i64::try_from(unix_seconds / 86_400).unwrap_or(i64::MAX / 2);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let index = usize::try_from(month - 1).unwrap_or(0);
    format!("{day} {} {year}", MONTHS[index.min(11)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_words_are_the_ux_notes_words() {
        assert_eq!(LOGIN_REQUIRED_WORD, "Login required");
        assert_eq!(ACCOUNT_DISABLED_WORD, "Account disabled");
        assert_eq!(SIGN_IN_AGAIN_WORD, "Sign in again");
        assert_eq!(NEEDS_NEWER_WORD, "Needs a newer Curvyo");
        assert_eq!(REQUIRES_LOGIN_REASON, "This cloud requires a login.");
    }

    #[test]
    fn the_deleted_group_has_one_alert_and_the_deleted_state_word() {
        assert_eq!(
            GROUP_DELETED_ALERT,
            "The cloud space of your devices was deleted. Every device keeps its work as local files."
        );
        assert_eq!(
            group_deleted_alert(true),
            "The cloud space of your devices was deleted. Every device keeps its work as local files."
        );
        assert_eq!(
            group_deleted_alert(false),
            "The cloud space of your devices was deleted."
        );
        assert_eq!(
            crate::cloud_storage_text::DELETED_STATE,
            "Deleted on the server"
        );
    }

    #[test]
    fn a_session_that_ended_says_sign_in_again_and_nobody_else_does() {
        assert_eq!(
            Access::LoginRequired.word(Who::SessionEnded),
            "Sign in again"
        );
        assert_eq!(Access::LoginRequired.word(Who::Browser), "Login required");
        assert_eq!(Access::LoginRequired.word(Who::Desktop), "Login required");
        assert_eq!(
            Access::AccountDisabled.word(Who::SessionEnded),
            "Account disabled"
        );
        assert_eq!(
            Access::NeedsNewer.word(Who::Desktop),
            "Needs a newer Curvyo"
        );
    }

    #[test]
    fn the_state_text_counts_the_changes_that_wait() {
        assert_eq!(
            state_text(Access::LoginRequired, Who::Browser, 0),
            "Login required"
        );
        assert_eq!(
            state_text(Access::LoginRequired, Who::SessionEnded, 3),
            "Sign in again, 3 changes waiting"
        );
        assert_eq!(
            state_text(Access::AccountDisabled, Who::Desktop, 1),
            "Account disabled, 1 change waiting"
        );
    }

    #[test]
    fn the_names_round_trip_the_hosts_words() {
        assert_eq!(Access::LoginRequired.name(), "login-required");
        assert_eq!(Access::AccountDisabled.name(), "account-disabled");
        assert_eq!(Access::NeedsNewer.name(), "needs-newer");
        assert_eq!(Who::from_word("desktop"), Who::Desktop);
        assert_eq!(Who::from_word("ended"), Who::SessionEnded);
        assert_eq!(Who::from_word("browser"), Who::Browser);
        assert_eq!(Who::from_word(""), Who::Browser);
    }

    #[test]
    fn a_signed_out_browser_is_asked_to_sign_in() {
        assert_eq!(
            login_required_browser(None),
            "This cloud requires a login. Sign in to keep syncing. Your work stays on this device."
        );
        assert_eq!(
            login_required_browser(Some("Box job")),
            "This cloud requires a login. Sign in to keep syncing Box job. Your work stays on this device."
        );
    }

    #[test]
    fn a_desktop_is_told_the_way_out_in_its_group_line_only() {
        assert_eq!(
            login_required_desktop(None),
            "This cloud requires a login. Sign in to this cloud and choose Link to my account. Your work stays on this device."
        );
        assert_eq!(
            login_required_desktop(Some("Box job")),
            "This cloud requires a login to keep syncing Box job. Your work stays on this device."
        );
    }

    #[test]
    fn a_disabled_account_never_names_a_maker() {
        assert_eq!(
            account_disabled(None),
            "The cloud admin disabled the account your devices belong to. Your work stays on this device. Ask your cloud admin."
        );
        assert_eq!(
            account_disabled(Some("Box job")),
            "Box job is closed on this cloud: the account it belongs to is disabled. Your copy stays here."
        );
    }

    #[test]
    fn an_old_app_hears_it_once_in_my_devices() {
        assert_eq!(
            NEEDS_NEWER_CURVYO,
            "This cloud requires a newer Curvyo. Update this app. Your work stays on this device."
        );
        assert_eq!(
            access_line(Access::NeedsNewer, Who::Browser, None),
            NEEDS_NEWER_CURVYO
        );
        assert_eq!(
            access_line(Access::NeedsNewer, Who::Browser, Some("Box job")),
            ""
        );
    }

    #[test]
    fn the_line_follows_who_is_refused() {
        assert_eq!(
            access_line(Access::LoginRequired, Who::SessionEnded, None),
            "Your sign-in has ended. Changes wait on this device until you sign in again."
        );
        assert_eq!(
            access_line(Access::LoginRequired, Who::Browser, None),
            login_required_browser(None)
        );
        assert_eq!(
            access_line(Access::LoginRequired, Who::Desktop, Some("Box job")),
            login_required_desktop(Some("Box job"))
        );
        assert_eq!(
            access_line(Access::AccountDisabled, Who::Desktop, None),
            account_disabled(None)
        );
    }

    #[test]
    fn the_grace_line_of_a_desktop_names_the_way_out() {
        assert_eq!(
            grace_devices_line(1_799_798_400),
            "Your devices need an account on this cloud from 13 Jan 2027. Sign in and choose Link to my account."
        );
    }

    #[test]
    fn a_refused_new_room_says_why_and_where() {
        assert_eq!(
            REQUIRES_LOGIN_TO_ADD,
            "This cloud requires a login to add rooms. Sign in to this cloud. Your work stays on this device."
        );
    }

    #[test]
    fn the_day_is_the_utc_day() {
        assert_eq!(day_text(0), "1 Jan 1970");
        assert_eq!(day_text(1_799_798_400), "13 Jan 2027");
        assert_eq!(day_text(1_799_798_400 - 1), "12 Jan 2027");
        // 2028-02-29, a leap day.
        assert_eq!(day_text(1_835_395_200), "29 Feb 2028");
    }
}
