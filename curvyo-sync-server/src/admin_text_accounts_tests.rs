//! The texts of the account commands, line by line (plan task B1.5, UX notes 14.7).

use curvyo_account_core::{InstanceSettings, effective_login};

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
            "ACCOUNT                           PROVIDER  NAME  CREATED     LAST SIGN-IN  ADMIN  SESSIONS"
        )
    );
    assert_eq!(
        lines.next(),
        Some(
            "9c2e41d07b4a55c0de11aa98b2f310aa  keycloak  marc  2026-12-13  2026-12-13    yes           2"
        )
    );
    assert_eq!(
        lines.next(),
        Some(
            "9c2e41d07b4a55c0de11aa98b2f310aa  keycloak  ben   2026-12-13  2026-12-13    -             0"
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
    let line =
        |providers, https| login_line(&settings, effective_login(settings.login, providers, https));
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
        account_setting_now(key, settings, &unreachable)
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
