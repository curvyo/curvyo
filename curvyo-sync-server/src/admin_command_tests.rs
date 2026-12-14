//! The command line's words and texts (UX notes 7.6, 15.11).

use curvyo_account_core::Day;

use super::*;

const ID: &str = "3fa9c2d1e07b4a55c0de11aa98b2f310";

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn run_line(line: &str) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&words(line), |_| None, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn the_command_lines_parse() {
    let command = |line: &str| parse(&words(line)).map(|p| p.command);
    assert_eq!(command("rooms"), Ok(Command::Rooms));
    assert_eq!(command("settings"), Ok(Command::Settings));
    assert_eq!(
        command(&format!("delete-room {ID} --confirm {ID}")),
        Ok(Command::DeleteRoom {
            id: ID.to_owned(),
            confirm: ID.to_owned()
        })
    );
    assert_eq!(
        command("settings set room_quota 5GB"),
        Ok(Command::SettingsSet {
            key: SettingKey::RoomQuota,
            value: SettingValue::Quota(Some(Bytes(5_000_000_000)))
        })
    );
    assert_eq!(
        command("settings set total_quota off"),
        Ok(Command::SettingsSet {
            key: SettingKey::TotalQuota,
            value: SettingValue::Quota(None)
        })
    );
    for (line, key, value) in [
        (
            "settings set login optional",
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
        ),
        (
            "settings set login off",
            SettingKey::Login,
            SettingValue::Login(Login::Off),
        ),
        (
            "settings set login required",
            SettingKey::Login,
            SettingValue::Login(Login::Required),
        ),
        (
            "settings set grace_days 14",
            SettingKey::GraceDays,
            SettingValue::Days(14),
        ),
        (
            "settings set grace_end 2027-02-01",
            SettingKey::GraceEnd,
            SettingValue::Day(Day::parse("2027-02-01").unwrap()),
        ),
        (
            "settings set create_on_first_login on",
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
        ),
        (
            "settings set create_on_first_login off",
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(false),
        ),
    ] {
        assert_eq!(
            command(line),
            Ok(Command::SettingsSet { key, value }),
            "{line}"
        );
    }
    assert_eq!(command("accounts"), Ok(Command::Accounts));
    assert_eq!(command("identities"), Ok(Command::Identities));
    let with_data = parse(&words("rooms --data /srv/curvyo")).unwrap();
    assert_eq!(with_data.config, words("--data /srv/curvyo"));
}

#[test]
fn the_account_command_lines_parse() {
    let command = |line: &str| parse(&words(line)).map(|p| p.command);
    assert_eq!(
        command("disable 9c2e41d0"),
        Ok(Command::Disable("9c2e41d0".to_owned()))
    );
    assert_eq!(
        command("enable 9c2e41d0"),
        Ok(Command::Enable("9c2e41d0".to_owned()))
    );
    assert_eq!(
        command("quota 9c2e41d0 5GB"),
        Ok(Command::Quota {
            account: "9c2e41d0".to_owned(),
            quota: Some(Bytes(5_000_000_000))
        })
    );
    assert_eq!(
        command("quota 9c2e41d0 none"),
        Ok(Command::Quota {
            account: "9c2e41d0".to_owned(),
            quota: None
        })
    );
    for bad in [
        "",
        "rooms extra",
        "delete-room",
        &format!("delete-room {ID}"),
        "settings set room_quota",
        "settings set room_quota 5 GB",
        "settings set login on",
        "settings set create_on_first_login optional",
        "settings set create_on_first_login true",
        "accounts extra",
        "disable",
        "enable a b",
        "quota 9c2e41d0",
        "quota 9c2e41d0 5 GB",
        "settings set grace_days -1",
        "settings set grace_days 70000",
        "settings set grace_end 2027-02-30",
        "settings set grace_end tomorrow",
        "settings set login on",
        "settings set room_quota five",
        "rooms --nope",
        "rooms --data",
        &format!("rooms --confirm {ID}"),
    ] {
        assert!(command(bad).is_err(), "{bad}");
    }
}

/// UX notes 7.6: a confirmation that does not match is refused with exit 2 before anything is
/// sent; there is no server here, and the answer is not "no cloud is running" (exit 1).
#[test]
fn a_confirmation_that_does_not_match_sends_nothing() {
    let data = tempfile::tempdir().unwrap();
    let other = "0".repeat(32);
    let line = format!(
        "delete-room {ID} --confirm {other} --data {}",
        data.path().display()
    );
    let (code, out, err) = run_line(&line);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "The confirmation does not match the room id. Nothing was deleted.\n"
    );
    let (code, _, err) = run_line(&format!(
        "delete-room abc --confirm abc --data {}",
        data.path().display()
    ));
    assert_eq!(code, 2);
    assert!(err.starts_with("abc is not a room id"), "{err}");
}

#[test]
fn without_a_socket_no_cloud_is_running_and_the_exit_is_1() {
    let data = tempfile::tempdir().unwrap();
    let (code, out, err) = run_line(&format!("rooms --data {}", data.path().display()));
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(
        err,
        format!("No Curvyo cloud is running on {}.\n", data.path().display())
    );
}

#[test]
fn a_wrong_command_line_prints_the_usage_and_exits_2() {
    let (code, out, err) = run_line("frobnicate");
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(
        err.contains("usage: curvyo-sync-server admin rooms"),
        "{err}"
    );
}
