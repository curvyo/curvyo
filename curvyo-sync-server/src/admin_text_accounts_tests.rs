//! The texts of the account commands, line by line (plan task B1.5, UX notes 14.7).

use curvyo_account_core::{InstanceSettings, UnixTime, effective_login};

use super::*;

fn account(name: &str, admin: bool, sessions: u64) -> AccountRow {
    AccountRow {
        account: "9c2e41d07b4a55c0de11aa98b2f310aa".to_owned(),
        provider: "keycloak".to_owned(),
        name: name.to_owned(),
        created: "2026-12-13".to_owned(),
        last_sign_in: "2026-12-13".to_owned(),
        admin,
        sessions,
        status: "enabled".to_owned(),
        quota: None,
        rooms: 4,
        bytes: 1_200_000_000,
    }
}

fn refused(reason: &str, name: &str, subject: &str) -> IdentityRow {
    IdentityRow {
        time: 1_797_172_320,
        provider: "keycloak".to_owned(),
        reference: "K7QD".to_owned(),
        reason: reason.to_owned(),
        name: name.to_owned(),
        subject: subject.to_owned(),
    }
}

/// UX notes 14.7: the header, a line per account, ADMIN `yes` or `-`, SESSIONS right aligned.
#[test]
fn the_accounts_table_is_the_ux_table() {
    let table = accounts_table(&[account("marc", true, 2), account("ben", false, 0)]);
    let mut lines = table.lines();
    assert_eq!(
        lines.next(),
        Some(
            "ACCOUNT                           PROVIDER  NAME  CREATED     LAST SIGN-IN  ADMIN  SESSIONS  STATE     ROOMS  SIZE    QUOTA"
        )
    );
    assert_eq!(
        lines.next(),
        Some(
            "9c2e41d07b4a55c0de11aa98b2f310aa  keycloak  marc  2026-12-13  2026-12-13    yes           2  -             4  1.2 GB  none"
        )
    );
    assert_eq!(
        lines.next(),
        Some(
            "9c2e41d07b4a55c0de11aa98b2f310aa  keycloak  ben   2026-12-13  2026-12-13    -             0  -             4  1.2 GB  none"
        )
    );
    assert_eq!(accounts_table(&[]), "No accounts yet.");
}

#[test]
fn a_name_is_cut_at_24_characters_and_a_control_character_prints_as_a_question_mark() {
    let long = accounts_table(&[account(&"n".repeat(30), false, 1)]);
    assert!(long.contains(&format!("{}...", "n".repeat(21))), "{long}");
    assert!(!long.contains(&"n".repeat(22)));
    let odd = accounts_table(&[account("a\u{1b}[31mb", false, 1)]);
    assert!(odd.contains("a?[31mb"), "{odd}");
    assert!(!odd.contains('\u{1b}'));
}

#[test]
fn the_identities_table_is_the_ux_table_with_the_subject_in_full() {
    let rows = [
        refused("no-account", "marc", "3f1c9e2a-77b0-4c1e-9a52-0d8e1f6b2c11"),
        refused("email-domain", "ben.example", "a81f00c4e5d2"),
    ];
    let text = identities_text(Login::Optional, 0, &rows, 1_800_000_000);
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("TIME              PROVIDER  REF   REASON         NAME         SUBJECT")
    );
    assert_eq!(
        lines.next(),
        Some(
            "2026-12-13 14:32  keycloak  K7QD  no account     marc         3f1c9e2a-77b0-4c1e-9a52-0d8e1f6b2c11"
        )
    );
    assert_eq!(
        lines.next(),
        Some("2026-12-13 14:32  keycloak  K7QD  e-mail domain  ben.example  a81f00c4e5d2")
    );
    assert_eq!(lines.next(), None);
}

#[test]
fn control_characters_in_a_name_or_subject_never_reach_the_terminal() {
    let rows = [refused("group", "x\u{7}y", "s\r\n\u{1b}[2Jt")];
    let text = identities_text(Login::Optional, 0, &rows, 1_800_000_000);
    assert!(text.contains("x?y"));
    assert!(text.ends_with("s???[2Jt"), "{text}");
    assert!(text.lines().count() == 2, "no injected line");
}

/// The reason `full` and its explanation (ux-notes 14.7).
#[test]
fn the_account_limit_has_a_reason_and_one_explanation() {
    let rows = [refused("full", "marc", "s")];
    let text = identities_text(Login::Optional, 0, &rows, 1_800_000_000);
    assert!(text.contains("account limit"), "{text}");
    assert!(text.ends_with("nobody new can sign in."), "{text}");
}

#[test]
fn an_empty_list_says_why() {
    assert_eq!(
        identities_text(Login::Off, 0, &[], 10),
        "Login is off: nobody signs in, so no sign-in is refused."
    );
    assert_eq!(
        identities_text(Login::Optional, 1_797_172_320, &[], 1_797_172_320 + 3_600),
        "No refused sign-ins since the server started at 2026-12-13 14:32."
    );
    assert_eq!(
        identities_text(Login::Optional, 1_797_172_320, &[], 1_797_172_320 + 86_400),
        "No refused sign-ins in the last 24 hours."
    );
}

#[test]
fn settings_show_the_login_and_the_login_in_force_when_they_differ() {
    let mut settings = InstanceSettings {
        login: Login::Optional,
        ..InstanceSettings::default()
    };
    let line = |providers, https| {
        login_line(
            &settings,
            effective_login(settings.login, providers, https),
            0,
        )
    };
    assert_eq!(line(1, true), "Login: optional");
    assert_eq!(
        line(1, false),
        "Login: optional (off: sign-in needs an https public_url)"
    );
    assert_eq!(
        line(0, true),
        "Login: optional (off: no OpenID provider is configured)"
    );
    assert_eq!(
        creation_line(&settings),
        "Accounts at first sign-in: not created"
    );
    settings.create_on_first_login = true;
    assert_eq!(
        creation_line(&settings),
        "Accounts at first sign-in: created"
    );
}

#[test]
fn the_setting_answers_are_sentences() {
    let mut settings = InstanceSettings {
        login: Login::Optional,
        ..InstanceSettings::default()
    };
    let now = |settings: &InstanceSettings, key, unreachable: &[&str]| {
        let unreachable: Vec<String> = unreachable.iter().map(|s| (*s).to_owned()).collect();
        let change = Change {
            unreachable,
            ..Change::default()
        };
        account_setting_now(key, settings, &change)
    };
    assert_eq!(
        now(&settings, SettingKey::Login, &[]),
        "Login is now optional."
    );
    assert_eq!(
        now(&settings, SettingKey::Login, &["keycloak"]),
        "Login is now optional. OpenID provider keycloak cannot be reached yet; sign-in with it fails until it answers."
    );
    assert_eq!(
        now(&settings, SettingKey::Login, &["keycloak", "authentik"]),
        "Login is now optional. OpenID providers keycloak, authentik cannot be reached yet; sign-in with them fails until they answer."
    );
    settings.login = Login::Off;
    assert_eq!(now(&settings, SettingKey::Login, &[]), "Login is now off.");
    assert_eq!(
        now(&settings, SettingKey::CreateOnFirstLogin, &[]),
        "New accounts are no longer created at the first sign-in. Only people named in an [[admin]] entry get a new account."
    );
    settings.create_on_first_login = true;
    assert!(
        now(&settings, SettingKey::CreateOnFirstLogin, &[])
            .starts_with("New accounts are now created")
    );
}

/// UX notes 15.11 (b2a): the settings answers about required, the grace and the rooms.
#[test]
fn the_required_answers_say_what_happens_to_rooms_without_an_account() {
    let required = InstanceSettings {
        login: Login::Required,
        grace_end: Some(UnixTime(1_799_798_400)),
        ..InstanceSettings::default()
    };
    let change = |unlinked, now| Change {
        rooms: Some(RoomCounts {
            total: 40,
            unlinked,
            unlinked_bytes: 1_000,
        }),
        now,
        ..Change::default()
    };
    assert_eq!(
        account_setting_now(SettingKey::Login, &required, &change(12, 1_797_235_200)),
        "Login is now required. 12 of 40 rooms have no account; they keep syncing until 2027-01-13 (30 days), then they are refused until an account links them. Their data stays."
    );
    assert_eq!(
        account_setting_now(SettingKey::Login, &required, &change(0, 1_797_235_200)),
        "Login is now required. Every room has an account."
    );
    assert_eq!(
        account_setting_now(SettingKey::Login, &required, &change(3, 1_799_798_400)),
        "Login is now required. 3 of 40 rooms have no account; they are refused now, until an account links them. Their data stays."
    );
    let optional = InstanceSettings {
        login: Login::Optional,
        ..InstanceSettings::default()
    };
    let back = Change {
        was_required: true,
        ..Change::default()
    };
    assert_eq!(
        account_setting_now(SettingKey::Login, &optional, &back),
        "Login is now optional. Rooms without an account sync again."
    );
    assert_eq!(
        account_setting_now(SettingKey::GraceDays, &required, &Change::default()),
        "The grace period is now 30 days. It starts when login becomes required."
    );
    let one = InstanceSettings {
        grace_days: 1,
        ..required
    };
    assert_eq!(
        account_setting_now(SettingKey::GraceDays, &one, &Change::default()),
        "The grace period is now 1 day. It starts when login becomes required."
    );
    assert_eq!(
        account_setting_now(SettingKey::GraceEnd, &required, &Change::default()),
        "Rooms without an account sync until 2027-01-13."
    );
    let effective = effective_login(Login::Required, 1, true);
    assert_eq!(
        login_line(&required, effective, 1_797_235_200),
        "Login: required (rooms without an account sync until 2027-01-13)"
    );
    assert_eq!(
        login_line(&required, effective, 1_799_798_400),
        "Login: required (rooms without an account are refused since 2027-01-13)"
    );
    assert_eq!(grace_line(&required), "Grace period: 30 days");
}

/// UX notes 15.11 (b2a): disable lists the rooms it refuses, enable and quota are one line.
#[test]
fn the_account_commands_answer_in_the_note_s_words() {
    let room = LinkedRoom {
        room: "3fa9c2d1e07b4a55c0de11aa98b2f310".to_owned(),
        bytes: 412_000_000,
        last_write: 1_796_824_920,
        members: 3,
        online: 1,
        also_used_by: vec!["ben".to_owned()],
        without_account: 0,
        connector: None,
    };
    let text = disabled_text(
        true,
        "9c2e41d07b4a55c0de11aa98b2f310aa",
        "marc",
        std::slice::from_ref(&room),
    );
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("Disabled marc (9c2e41d0). Their sessions ended; these rooms are refused now:")
    );
    assert_eq!(
        lines.next(),
        Some("ROOM      SIZE     LAST WRITE  MEMBERS  ONLINE  ALSO USED BY")
    );
    assert_eq!(
        lines.next(),
        Some("3fa9c2d1  412 MB   2026-12-09        3       1  ben")
    );
    assert_eq!(lines.next(), None);
    assert_eq!(disabled_text(false, "x", "marc", &[]), "Already disabled.");
    assert_eq!(
        disabled_text(true, "9c2e41d07b4a55c0de11aa98b2f310aa", "marc", &[]),
        "Disabled marc (9c2e41d0). Their sessions ended. No room is linked to this account."
    );
    assert_eq!(
        enabled_text(true, "9c2e41d07b4a55c0de11aa98b2f310aa", "marc"),
        "Enabled marc (9c2e41d0). Their rooms are open again."
    );
    assert_eq!(enabled_text(false, "x", "marc"), "Not disabled.");
    assert_eq!(
        quota_text("marc", Some(5_000_000_000)),
        "Quota of marc is now 5 GB."
    );
    assert_eq!(quota_text("marc", None), "marc has no quota now.");
}

/// UX notes 15.11 (b2b): the dry run lists the rooms and gives the command that deletes; the
/// deletion and Allow answer in the note's words.
#[test]
fn delete_account_and_allow_answer_in_the_notes_words() {
    let id = "9c2e41d07b4a55c0de11aa98b2f310aa";
    let room = |bytes, without_account| LinkedRoom {
        room: "3fa9c2d1e07b4a55c0de11aa98b2f310".to_owned(),
        bytes,
        last_write: 1_796_824_920,
        members: 3,
        online: 0,
        also_used_by: vec!["ben".to_owned()],
        without_account,
        connector: None,
    };
    let text = delete_dry_run(
        id,
        "marc",
        &[room(412_000_000, 1), room(1_000_000_000, 0)],
        &[],
    );
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "ROOM      SIZE     LAST WRITE  MEMBERS  ONLINE  ALSO USED BY"
    );
    assert!(lines[1].ends_with("ben, 1 without an account"), "{text}");
    assert_eq!(
        lines[3],
        format!(
            "Nothing was deleted. To delete marc and these 2 rooms (1.4 GB), run: admin \
             delete-account 9c2e41d0 --confirm {id}"
        )
    );
    assert_eq!(
        delete_dry_run(id, "marc", &[], &[]),
        format!(
            "Nothing was deleted. To delete marc, run: admin delete-account 9c2e41d0 --confirm {id}"
        )
    );
    assert!(
        delete_dry_run(id, "marc", &[room(5_000, 0)], &[]).contains("marc and this room (5 kB)")
    );
    assert_eq!(
        deleted_text(id, "marc", (3, 1_400_000_000, 0, 0)),
        "Deleted marc (9c2e41d0) and 3 rooms (1.4 GB). Their devices are told when they connect."
    );
    assert_eq!(
        deleted_text(id, "marc", (0, 0, 0, 0)),
        "Deleted marc (9c2e41d0). No room was linked to it."
    );
    assert!(deleted_text(id, "marc", (2, 10, 0, 1)).contains("the account stays"));
    assert_eq!(
        allowed_text("K7QD", "marc", "keycloak"),
        "Allowed K7QD: an account for marc (keycloak) was created. They sign in again."
    );
}
