//! The words of the cloud admin page, checked against `specs/yccg-cloud/ux-notes.md` 15.7 to 15.12.

use super::*;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_fixed_words_are_the_ux_notes_words() {
    assert_eq!(ADMIN_TITLE, "Curvyo cloud admin");
    assert_eq!(BACK_TO_CURVYO, "Back to Curvyo");
    assert_eq!(FIND_ACCOUNT, "Find account");
    assert_eq!(SIGN_IN_REQUESTS, "Sign-in requests");
    assert_eq!(LOGIN_AND_QUOTAS, "Login and quotas");
    assert_eq!(PROVIDERS_AND_ADMINS, "Providers and admins");
    assert_eq!(
        PROVIDERS_TOOLTIP,
        "Set in the configuration file on the server."
    );
    assert_eq!(
        [GRACE_ENDS, GRACE_ENDED, LOGIN_REQUIRED, REQUIRE_LOGIN],
        [
            "Grace period ends",
            "Grace period ended",
            "Login required",
            "Require login"
        ]
    );
    assert_eq!(CREATE_ON_FIRST_LOGIN, "Create accounts at first sign-in");
    assert_eq!(
        CREATE_TOOLTIP,
        "The e-mail domain and group filters of each provider still apply."
    );
    assert_eq!(
        [DISABLE, ENABLE, DELETE, ALLOW, ALLOWED],
        ["Disable", "Enable", "Delete", "Allow", "Allowed"]
    );
    assert_eq!([DISABLING, DELETING], ["Disabling...", "Deleting..."]);
    assert_eq!(COUNTING_ROOMS, "Counting rooms...");
}

#[test]
fn the_refusals_are_the_ux_notes_words() {
    assert_eq!(ENTER_A_SIZE, "Enter a size in GB.");
    assert_eq!(SIZE_TOO_SMALL, "Must be at least 0.001 GB.");
    assert_eq!(ENTER_A_DATE, "Enter a date as 2027-01-13.");
    assert_eq!(DATE_IN_THE_PAST, "Must be today or later.");
    assert_eq!(NO_PROVIDER, "Configure an OpenID provider first.");
    assert_eq!(NO_HTTPS, "Sign-in needs an https public_url.");
    assert_eq!(
        ADMIN_FRESH_SIGN_IN,
        "Admin functions need a sign-in from the last 12 hours."
    );
    assert_eq!(
        ADMIN_RIGHTS_ENDED,
        "Your admin rights ended. Sign in again."
    );
    assert_eq!(
        NO_REFUSED_SIGN_INS,
        "No refused sign-ins in the last 24 hours."
    );
    assert_eq!(
        ACCOUNT_LIMIT_REASON,
        "The cloud holds 10,000 accounts. Delete one first."
    );
    assert_eq!(
        OWN_ACCOUNT_REASON,
        "This is your own account. Delete it with Delete my account in the Share tab."
    );
}

#[test]
fn the_accounts_tooltip_counts() {
    assert_eq!(accounts_tooltip(12), "12 accounts");
    assert_eq!(accounts_tooltip(1), "1 account");
    assert_eq!(accounts_tooltip(0), "0 accounts");
}

#[test]
fn a_day_is_shown_as_the_app_shows_days() {
    assert_eq!(iso_day_text("2026-12-13"), "13 Dec 2026");
    assert_eq!(iso_day_text("2027-01-05"), "5 Jan 2027");
    assert_eq!(iso_day_text("soon"), "soon");
    assert_eq!(iso_day_text("2027-13-01"), "2027-13-01");
    assert_eq!(iso_day_text("2027-00-01"), "2027-00-01");
}

#[test]
fn a_request_time_is_the_utc_day_and_minute() {
    // 2026-12-13 14:32:10 UTC.
    assert_eq!(request_time_text(1_797_172_330), "13 Dec 14:32");
    // 2027-01-13 00:05:00 UTC.
    assert_eq!(request_time_text(1_799_798_700), "13 Jan 00:05");
}

#[test]
fn sizes_and_quotas_use_the_one_size_text() {
    assert_eq!(quota_text(Some(5_000_000_000)), "5 GB");
    assert_eq!(quota_text(None), "None");
    assert_eq!(bytes_text(1_200_000_000), "1.2 GB");
    assert_eq!(bytes_text(412_000_000), "412 MB");
}

#[test]
fn the_row_names_name_the_account() {
    assert_eq!(room_short("3fa9c2d1aabbccdd00112233445566ff"), "3fa9c2d1");
    assert_eq!(details_name("marc"), "marc, details");
    assert_eq!(rooms_caption("marc"), "Rooms of marc");
    assert_eq!(allow_name("marc", "K7QD"), "Allow marc, reference K7QD");
    assert_eq!(type_to_delete("marc"), "Type marc to delete");
    assert_eq!(type_to_delete_reason("marc"), "Type marc to delete.");
}

#[test]
fn disable_names_the_rooms_that_close() {
    assert_eq!(
        disable_confirm("marc", 3),
        "Disable marc? Their sessions end and these 3 rooms close within a minute, for marc's devices and for everyone else in them. Nothing is deleted; Enable opens them again."
    );
    assert_eq!(
        disable_confirm("marc", 0),
        "Disable marc? Their sessions end within a minute."
    );
    assert!(disable_confirm("marc", 1).contains("this room closes within a minute"));
}

#[test]
fn a_disable_without_an_answer_names_the_account() {
    assert_eq!(
        disable_failed("marc"),
        "Could not disable marc: the server did not answer in time."
    );
}

#[test]
fn delete_names_the_rooms_and_the_bytes() {
    assert_eq!(
        delete_confirm("marc", 3, 1_400_000_000),
        "Delete marc and their 3 rooms (1.4 GB) from this cloud? The rooms are deleted for marc's devices and for everyone else in them; marc's key backups on this cloud go too. Every device keeps its copy as local files. This cannot be undone."
    );
    assert_eq!(
        delete_confirm("marc", 1, 412_000_000),
        "Delete marc and their room (412 MB) from this cloud? The room is deleted for marc's devices and for everyone else in it; marc's key backups on this cloud go too. Every device keeps its copy as local files. This cannot be undone."
    );
    assert_eq!(
        delete_confirm("marc", 0, 0),
        "Delete marc from this cloud? This cannot be undone."
    );
}

#[test]
fn also_used_by_cuts_at_three_names() {
    assert_eq!(also_used_by(&[], 0), "-");
    assert_eq!(
        also_used_by(&names(&["ben"]), 1),
        "ben, 1 member without an account"
    );
    assert_eq!(
        also_used_by(&names(&["ben", "eva", "ana"]), 0),
        "ben, eva, ana"
    );
    assert_eq!(
        also_used_by(&names(&["a", "b", "c", "d", "e", "f", "g"]), 2),
        "a, b, c and 4 more, 2 members without an account"
    );
    assert_eq!(also_used_by(&[], 3), "3 members without an account");
}

#[test]
fn the_summary_row_names_the_rooms_left_out() {
    assert_eq!(more_rooms(14, 3_100_000_000), "and 14 more rooms, 3.1 GB");
    assert_eq!(more_rooms(1, 5_000), "and 1 more room, 5 kB");
}

#[test]
fn require_login_counts_the_rooms_without_an_account() {
    assert_eq!(
        require_login_confirm(12, 40, 30),
        "Require a login on this cloud? 12 of 40 rooms have no account. They keep syncing for the grace period, then this cloud refuses them until an account links them; their data stays. From now on only a signed-in account and the devices linked to it can create a room."
    );
    assert_eq!(
        require_login_confirm(0, 40, 30),
        "Require a login on this cloud? Every room has an account. From now on only a signed-in account and the devices linked to it can create a room."
    );
    assert!(require_login_confirm(1, 40, 30).contains("1 of 40 rooms has no account."));
}

/// b2b UX review S3: one room reads "It ... it ... its", never "They ... them".
#[test]
fn require_login_with_one_room_speaks_in_the_singular() {
    assert_eq!(
        require_login_confirm(1, 2, 30),
        "Require a login on this cloud? 1 of 2 rooms has no account. It keeps syncing for the grace period, then this cloud refuses it until an account links it; its data stays. From now on only a signed-in account and the devices linked to it can create a room."
    );
    let at_once = require_login_confirm(1, 2, 0);
    assert!(
        at_once
            .contains("This cloud refuses it at once until an account links it; its data stays.")
    );
    assert!(!at_once.contains("them") && !at_once.contains("They"));
}

/// S5 and S4 and S7: the failed delete's own line, the state word, the reworded own-row reason.
#[test]
fn a_failed_delete_a_deleting_account_and_the_own_row_have_their_own_words() {
    assert_eq!(
        delete_failed("marc"),
        "Could not delete marc: the cloud could not save it. Try again."
    );
    assert_ne!(delete_failed("marc"), STORE_FAILED);
    assert_eq!(DELETING_WORD, "Deleting");
    assert_eq!(
        OWN_ACCOUNT_REASON,
        "This is your own account. Delete it with Delete my account in the Share tab."
    );
    assert!(!OWN_ACCOUNT_REASON.contains("account panel"));
}

#[test]
fn a_grace_of_zero_refuses_at_once() {
    assert!(require_login_confirm(12, 40, 0).contains(
        "This cloud refuses them at once until an account links them; their data stays."
    ));
    assert!(!require_login_confirm(12, 40, 0).contains("grace period"));
}

#[test]
fn the_grace_tooltip_counts_rooms() {
    assert_eq!(grace_tooltip(12), "12 rooms without an account");
    assert_eq!(grace_tooltip(1), "1 room without an account");
}

#[test]
fn the_login_tooltip_says_the_effective_setting() {
    // 2027-01-13.
    assert_eq!(
        login_tooltip(true, Some(1_799_798_400), false),
        "Rooms without an account need one from 13 Jan 2027."
    );
    assert_eq!(
        login_tooltip(true, Some(1_799_798_400), true),
        "Rooms without an account are refused since 13 Jan 2027."
    );
    assert_eq!(
        login_tooltip(false, None, false),
        "Rooms can be made without an account."
    );
    assert_eq!(
        login_tooltip(true, None, true),
        "Rooms without an account are refused."
    );
}

#[test]
fn provider_filters_and_admins_read_as_plain_text() {
    assert_eq!(
        filters_text(Some("example.org"), Some("curvyo-users")),
        "e-mail domain example.org, group curvyo-users"
    );
    assert_eq!(filters_text(None, None), "-");
    assert_eq!(admin_group("curvyo-admins"), "Group curvyo-admins");
    assert_eq!(
        admin_subject("3f1c9e2a-77b0-4c1e-9a52-0d8e1f6b2c11"),
        "Subject 3f1c9e2a...1f6b2c11"
    );
    assert_eq!(admin_subject("root"), "Subject root");
}

#[test]
fn a_middle_cut_keeps_both_ends() {
    assert_eq!(middle_cut("abcdefghijklmnop", 16), "abcdefghijklmnop");
    assert_eq!(middle_cut("abcdefghijklmnopq", 16), "abcdefgh...jklmnopq");
    assert_eq!(middle_cut("short", 16), "short");
}

#[test]
fn each_reason_has_its_word() {
    assert_eq!(reason_text("no-account"), "No account");
    assert_eq!(reason_text("email-domain"), "E-mail domain");
    assert_eq!(reason_text("group"), "Group");
    assert_eq!(reason_text("disabled"), "Disabled");
    assert_eq!(reason_text("full"), "Account limit");
}

#[test]
fn d3_87_a_connector_room_reads_online_since_or_offline() {
    assert_eq!(connector_seen_text(None), "offline");
    assert_eq!(
        connector_seen_text(Some(1_765_636_320)),
        format!("online since {}", request_time_text(1_765_636_320))
    );
    assert_eq!(CONNECTOR, "Connector");
}
