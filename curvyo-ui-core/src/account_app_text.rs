//! The words of a desktop sign-in and of the sessions list (`specs/yccg-cloud/ux-notes.md` 16.8):
//! the waiting row, the page on `127.0.0.1`, the key-store refusal and the rows of Sessions.

use crate::account_text::{
    SIGN_IN_INCOMPLETE, cannot_reach_provider_text, refused_text, throttled_text_for_wait,
};
use crate::cloud_access_text::day_text;

/// The unix seconds in one day.
const DAY: i64 = 86_400;

/// The status line of a button that opened no browser.
pub const BROWSER_NOT_OPENED: &str =
    "Could not open a browser. Open this address in a browser on this computer:";
/// The accessible name of the shown start address.
pub const SIGN_IN_ADDRESS: &str = "Sign-in address";
/// The loopback page's title.
pub const LOOPBACK_TITLE: &str = "Curvyo";
/// The disclosure row of the sessions list.
pub const SESSIONS: &str = "Sessions";
/// A browser's row.
pub const SESSION_BROWSER: &str = "Browser";
/// A desktop app's row.
pub const SESSION_APP: &str = "Desktop app";
/// The text link after ten rows.
pub const SHOW_ALL: &str = "Show all";
/// The tooltip of a row's button.
pub const REVOKE_TOOLTIP: &str = "Sign out";
/// The one operating sentence the page on `127.0.0.1` ends with.
const CLOSE_TAB: &str = "You can close this tab.";

/// The tooltip's second line of a provider's button on the desktop.
#[must_use]
pub fn sign_in_app_tooltip(provider: &str) -> String {
    format!("Opens {provider}'s sign-in in your browser.")
}

/// The status line while the browser is open.
#[must_use]
pub fn waiting_text(provider: &str) -> String {
    format!("Signing in with {provider} in your browser...")
}

/// The refusal when no key store keeps the sign-in; `cloud` is the cloud's address as shown.
#[must_use]
pub fn no_key_store_text(cloud: &str) -> String {
    format!(
        "This computer has no key store to keep a sign-in. Your devices can still be linked from a browser at {cloud}."
    )
}

/// How a desktop sign-in ended when it did not sign in; the provider is named by its shown name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended<'a> {
    /// Refused by the cloud's policy, with the reference.
    Refused(&'a str),
    /// The provider does not answer.
    Unreachable(&'a str),
    /// Too many attempts: the wait in seconds.
    Throttled(u64),
    /// Anything else.
    Incomplete,
}

/// The sentence of an outcome: the app shows it under the button, the page on `127.0.0.1` ends
/// with it, so the two never differ.
#[must_use]
pub fn outcome_sentence(ended: Ended<'_>) -> String {
    match ended {
        Ended::Refused(reference) => refused_text(reference),
        Ended::Unreachable(provider) => cannot_reach_provider_text(provider),
        Ended::Throttled(wait) => throttled_text_for_wait(wait),
        Ended::Incomplete => SIGN_IN_INCOMPLETE.to_owned(),
    }
}

/// The page's paragraph after a sign-in.
#[must_use]
pub fn loopback_signed_in(cloud: &str) -> String {
    format!("Signed in to {cloud}. {CLOSE_TAB}")
}

/// The page's paragraph after any other outcome.
#[must_use]
pub fn loopback_outcome(sentence: &str) -> String {
    format!("{sentence} {CLOSE_TAB}")
}

/// The whole page on `127.0.0.1`: one paragraph, no script, no image, no link, nothing fetched,
/// inline style only, light and dark by `prefers-color-scheme`; the text is escaped.
#[must_use]
pub fn loopback_page(paragraph: &str) -> String {
    let mut text = String::with_capacity(paragraph.len());
    for c in paragraph.chars() {
        match c {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '"' => text.push_str("&quot;"),
            '\'' => text.push_str("&#39;"),
            c => text.push(c),
        }
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{LOOPBACK_TITLE}</title><style>\
html{{color-scheme:light dark}}\
body{{margin:0;padding:48px 16px;font:16px/1.5 system-ui,sans-serif;background:#f4f4f5;color:#18181b}}\
main{{max-width:480px;margin:0 auto}}\
@media (prefers-color-scheme:dark){{body{{background:#18181b;color:#f4f4f5}}}}\
</style></head><body><main><p>{text}</p></main></body></html>"
    )
}

/// The local day number of unix `seconds` at `offset` seconds east of UTC.
fn local_day(seconds: u64, offset: i64) -> i64 {
    (i64::try_from(seconds).unwrap_or(i64::MAX / 2) + offset).div_euclid(DAY)
}

/// "13 Dec 2026": the day of `seconds` in the local time zone.
fn shown_day(seconds: u64, offset: i64) -> String {
    let local = i64::try_from(seconds).unwrap_or(i64::MAX / 2) + offset;
    day_text(u64::try_from(local).unwrap_or(0))
}

/// "today", "yesterday" or the day.
fn last_use_day(last_use: u64, now: u64, offset: i64) -> String {
    match local_day(now, offset) - local_day(last_use, offset) {
        ..=0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        _ => shown_day(last_use, offset),
    }
}

/// "Browser" or "Desktop app".
#[must_use]
pub const fn kind_name(app: bool) -> &'static str {
    if app { SESSION_APP } else { SESSION_BROWSER }
}

/// A row's second line: "Signed in 13 Dec 2026 · last used today"; the row of this device has no
/// last use. `offset` is the local time zone in seconds east of UTC.
#[must_use]
pub fn session_line(created: u64, last_use: u64, now: u64, offset: i64, own: bool) -> String {
    let signed_in = format!("Signed in {}", shown_day(created, offset));
    if own {
        signed_in
    } else {
        format!(
            "{signed_in} \u{b7} last used {}",
            last_use_day(last_use, now, offset)
        )
    }
}

/// A row's accessible name: "Desktop app, this device, signed in 13 Dec 2026" or "Browser,
/// signed in 13 Dec 2026, last used today".
#[must_use]
pub fn session_name(
    app: bool,
    created: u64,
    last_use: u64,
    now: u64,
    offset: i64,
    own: bool,
) -> String {
    let kind = kind_name(app);
    let signed_in = format!("signed in {}", shown_day(created, offset));
    if own {
        format!(
            "{kind}, {}, {signed_in}",
            crate::membership_text::THIS_DEVICE
        )
    } else {
        format!(
            "{kind}, {signed_in}, last used {}",
            last_use_day(last_use, now, offset)
        )
    }
}

/// The accessible name of a row's Sign out button.
#[must_use]
pub fn revoke_name(app: bool, created: u64, offset: i64) -> String {
    let kind = if app { "desktop app" } else { "browser" };
    format!(
        "Sign out the {kind} signed in {}",
        shown_day(created, offset)
    )
}

/// The disclosure row's accessible name: "Sessions, 3".
#[must_use]
pub fn sessions_name(count: usize) -> String {
    format!("{SESSIONS}, {count}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-13 23:30:00 UTC.
    const CREATED: u64 = 1_797_204_600;
    /// 2026-12-15 00:30:00 UTC.
    const NOW: u64 = 1_797_294_600;

    #[test]
    fn the_desktop_lines_are_the_ux_notes_words() {
        assert_eq!(
            sign_in_app_tooltip("Keycloak"),
            "Opens Keycloak's sign-in in your browser."
        );
        assert_eq!(
            waiting_text("Keycloak"),
            "Signing in with Keycloak in your browser..."
        );
        assert_eq!(
            no_key_store_text("cloud.lan"),
            "This computer has no key store to keep a sign-in. Your devices can still be linked from a browser at cloud.lan."
        );
    }

    #[test]
    fn the_page_and_the_app_say_the_same_sentence() {
        let refused = outcome_sentence(Ended::Refused("K7QD"));
        assert_eq!(
            loopback_outcome(&refused),
            "This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD. You can close this tab."
        );
        assert_eq!(
            loopback_outcome(&outcome_sentence(Ended::Unreachable("Keycloak"))),
            "Cannot reach Keycloak. Try again later. You can close this tab."
        );
        assert_eq!(
            loopback_outcome(&outcome_sentence(Ended::Incomplete)),
            "Sign-in did not complete. Try again. You can close this tab."
        );
        assert_eq!(
            outcome_sentence(Ended::Throttled(240)),
            "Too many sign-in attempts from this network. Try again in 4 minutes."
        );
        assert_eq!(
            loopback_signed_in("cloud.lan"),
            "Signed in to cloud.lan. You can close this tab."
        );
    }

    #[test]
    fn the_page_has_no_script_no_link_no_image_and_escapes_its_text() {
        let page = loopback_page(&loopback_signed_in("<b>\"x\" & 'y'</b>"));
        for banned in ["<script", "<a ", "<img", "<link", "http", "src=", "<iframe"] {
            assert!(!page.contains(banned), "{banned}");
        }
        assert!(page.contains("lang=\"en\"") && page.contains("<title>Curvyo</title>"));
        assert!(page.contains("&lt;b&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/b&gt;"));
        assert!(!page.contains("<b>"));
        assert!(page.contains("prefers-color-scheme:dark"));
    }

    #[test]
    fn rows_name_their_days_in_the_local_time_zone() {
        // UTC: created 13 Dec, now 15 Dec 00:30: used "now" is today.
        assert_eq!(
            session_line(CREATED, NOW, NOW, 0, false),
            "Signed in 13 Dec 2026 \u{b7} last used today"
        );
        assert_eq!(
            session_line(CREATED, CREATED, NOW, 0, false),
            "Signed in 13 Dec 2026 \u{b7} last used 13 Dec 2026"
        );
        // One hour east: the creation is already the 14th; 21:30 UTC on the 14th is "yesterday".
        let last = NOW - 3 * 3_600;
        assert_eq!(
            session_line(CREATED, last, NOW, 3_600, false),
            "Signed in 14 Dec 2026 \u{b7} last used yesterday"
        );
        assert_eq!(
            session_line(CREATED, NOW, NOW, 0, true),
            "Signed in 13 Dec 2026"
        );
        // A day before the epoch in a far west zone does not wrap.
        assert_eq!(session_line(0, 0, 0, -43_200, true), "Signed in 1 Jan 1970");
    }

    #[test]
    fn names_say_the_kind_and_this_device() {
        assert_eq!(
            session_name(true, CREATED, NOW, NOW, 0, true),
            "Desktop app, this device, signed in 13 Dec 2026"
        );
        assert_eq!(
            session_name(false, CREATED, NOW, NOW, 0, false),
            "Browser, signed in 13 Dec 2026, last used today"
        );
        assert_eq!(
            revoke_name(true, CREATED, 0),
            "Sign out the desktop app signed in 13 Dec 2026"
        );
        assert_eq!(
            revoke_name(false, CREATED, 0),
            "Sign out the browser signed in 13 Dec 2026"
        );
        assert_eq!(sessions_name(3), "Sessions, 3");
        assert_eq!(
            (kind_name(true), kind_name(false)),
            ("Desktop app", "Browser")
        );
    }
}
