//! The admin socket's wire, line by line (ADR 1zr0 notes 2026-12-13 and 2026-12-14).

use curvyo_account_core::{Bytes, LoginOff, effective_login};

use super::*;

const ROOM: RoomId = RoomId([0xab; 16]);
const HEX: &str = "abababababababababababababababab";

fn set(key: SettingKey, value: SettingValue) -> Request {
    Request::SettingsSet { key, value }
}

/// The wire of ADR 1zr0's notes, line by line.
#[test]
fn requests_parse_as_the_adr_spells_them() {
    assert_eq!(Request::parse(r#"{"command":"rooms"}"#), Ok(Request::Rooms));
    assert_eq!(
        Request::parse(r#"{"command":"settings"}"#),
        Ok(Request::Settings)
    );
    assert_eq!(
        Request::parse(r#"{"command":"accounts"}"#),
        Ok(Request::Accounts)
    );
    assert_eq!(
        Request::parse(r#"{"command":"identities"}"#),
        Ok(Request::Identities)
    );
    assert_eq!(
        Request::parse(&format!(r#"{{"command":"delete-room","room":"{HEX}"}}"#)),
        Ok(Request::DeleteRoom(ROOM))
    );
    assert_eq!(
        Request::parse(r#"{"command":"settings-set","key":"room_quota","value":5000000000}"#),
        Ok(set(
            SettingKey::RoomQuota,
            SettingValue::Quota(Some(Bytes(5_000_000_000)))
        ))
    );
    assert_eq!(
        Request::parse(r#"{"command":"settings-set","key":"total_quota","value":null}"#),
        Ok(set(SettingKey::TotalQuota, SettingValue::Quota(None)))
    );
    assert_eq!(
        Request::parse(r#"{"command":"settings-set","key":"login","value":"optional"}"#),
        Ok(set(SettingKey::Login, SettingValue::Login(Login::Optional)))
    );
    assert_eq!(
        Request::parse(r#"{"command":"settings-set","key":"login","value":"off"}"#),
        Ok(set(SettingKey::Login, SettingValue::Login(Login::Off)))
    );
    for (word, login) in [
        ("off", Login::Off),
        ("optional", Login::Optional),
        ("required", Login::Required),
    ] {
        assert_eq!(
            Request::parse(&format!(
                r#"{{"command":"settings-set","key":"login","value":"{word}"}}"#
            )),
            Ok(set(SettingKey::Login, SettingValue::Login(login)))
        );
    }
    assert_eq!(
        Request::parse(r#"{"command":"settings-set","key":"grace_days","value":14}"#),
        Ok(set(SettingKey::GraceDays, SettingValue::Days(14)))
    );
    assert_eq!(
        Request::parse(r#"{"command":"settings-set","key":"grace_end","value":"2027-02-01"}"#),
        Ok(set(
            SettingKey::GraceEnd,
            SettingValue::Day(curvyo_account_core::Day::parse("2027-02-01").unwrap())
        ))
    );
    let account = AccountId([0xab; 16]);
    assert_eq!(
        Request::parse(&format!(
            r#"{{"command":"account-disable","account":"{HEX}"}}"#
        )),
        Ok(Request::AccountDisable(account))
    );
    assert_eq!(
        Request::parse(&format!(
            r#"{{"command":"account-enable","account":"{HEX}"}}"#
        )),
        Ok(Request::AccountEnable(account))
    );
    assert_eq!(
        Request::parse(&format!(
            r#"{{"command":"account-quota","account":"{HEX}","quota":5000000}}"#
        )),
        Ok(Request::AccountQuota {
            account,
            quota: Some(Bytes(5_000_000))
        })
    );
    assert_eq!(
        Request::parse(&format!(
            r#"{{"command":"account-quota","account":"{HEX}","quota":null}}"#
        )),
        Ok(Request::AccountQuota {
            account,
            quota: None
        })
    );
    assert_eq!(
        Request::parse(r#"{"command":"settings-set","key":"create_on_first_login","value":true}"#),
        Ok(set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true)
        ))
    );
}

#[test]
fn anything_else_is_invalid_or_an_unknown_command() {
    for bad in [
        "",
        "not json",
        "[]",
        "{}",
        r#"{"command":5}"#,
        r#"{"command":"rooms","x":1}"#,
        r#"{"command":"accounts","x":1}"#,
        r#"{"command":"delete-room"}"#,
        r#"{"command":"delete-room","room":"AB"}"#,
        r#"{"command":"delete-room","room":"ABABABABABABABABABABABABABABABAB"}"#,
        r#"{"command":"settings-set","key":"room_quota"}"#,
        r#"{"command":"settings-set","key":"login","value":1}"#,
        r#"{"command":"settings-set","key":"grace_days","value":-1}"#,
        r#"{"command":"settings-set","key":"grace_days","value":"7"}"#,
        r#"{"command":"settings-set","key":"grace_days","value":70000}"#,
        r#"{"command":"settings-set","key":"grace_end","value":"2027-02-30"}"#,
        r#"{"command":"settings-set","key":"grace_end","value":20270201}"#,
        r#"{"command":"account-disable"}"#,
        r#"{"command":"account-disable","account":"AB"}"#,
        r#"{"command":"account-disable","account":"abababababababababababababababab","x":1}"#,
        r#"{"command":"account-quota","account":"abababababababababababababababab"}"#,
        r#"{"command":"account-quota","account":"abababababababababababababababab","quota":"5"}"#,
        r#"{"command":"settings-set","key":"login","value":"on"}"#,
        r#"{"command":"settings-set","key":"login","value":true}"#,
        r#"{"command":"settings-set","key":"create_on_first_login","value":"on"}"#,
        r#"{"command":"settings-set","key":"create_on_first_login","value":null}"#,
        r#"{"command":"settings-set","key":"grace","value":1}"#,
        r#"{"command":"settings-set","key":"room_quota","value":-1}"#,
        r#"{"command":"settings-set","key":"room_quota","value":"5GB"}"#,
    ] {
        assert_eq!(Request::parse(bad), Err(ErrorWord::Invalid), "{bad}");
    }
    assert_eq!(
        Request::parse(r#"{"command":"reset-password"}"#),
        Err(ErrorWord::UnknownCommand)
    );
}

#[test]
fn requests_survive_their_own_line_and_go_to_their_owner() {
    for request in [
        Request::Rooms,
        Request::Settings,
        Request::Accounts,
        Request::Identities,
        Request::DeleteRoom(ROOM),
        set(SettingKey::TotalQuota, SettingValue::Quota(Some(Bytes(9)))),
        set(SettingKey::TotalQuota, SettingValue::Quota(None)),
        set(SettingKey::Login, SettingValue::Login(Login::Optional)),
        set(SettingKey::CreateOnFirstLogin, SettingValue::Flag(false)),
        set(SettingKey::Login, SettingValue::Login(Login::Required)),
        set(SettingKey::GraceDays, SettingValue::Days(0)),
        set(
            SettingKey::GraceEnd,
            SettingValue::Day(curvyo_account_core::Day::parse("2027-02-01").unwrap()),
        ),
        Request::AccountDisable(AccountId([0xab; 16])),
        Request::AccountEnable(AccountId([0xab; 16])),
        Request::AccountQuota {
            account: AccountId([0xab; 16]),
            quota: None,
        },
        Request::AccountQuota {
            account: AccountId([0xab; 16]),
            quota: Some(Bytes(7)),
        },
    ] {
        assert_eq!(Request::parse(&request.to_line()), Ok(request));
    }
    assert!(Request::Rooms.for_hub() && Request::DeleteRoom(ROOM).for_hub());
    assert!(!Request::Settings.for_hub() && !Request::Accounts.for_hub());
    assert!(!Request::Identities.for_hub());
    assert!(!Request::AccountDisable(AccountId([1; 16])).for_hub());
}

fn settings_reply(
    settings: InstanceSettings,
    providers: usize,
    unreachable: Option<Vec<String>>,
) -> Reply {
    Reply::Settings {
        effective: effective_login(settings.login, providers, true),
        settings,
        unreachable,
        rooms: None,
    }
}

/// The exact reply lines, with their field names and order.
#[test]
fn replies_are_the_adrs_lines() {
    let rooms = Reply::Rooms(vec![RoomRow {
        room: HEX.to_owned(),
        bytes: 7,
        records: 3,
        devices: 2,
        last_activity: 1_800_000_000,
        account: Some(HEX.to_owned()),
        group: true,
    }]);
    assert_eq!(
        rooms.to_line(),
        format!(
            r#"{{"ok":true,"rooms":[{{"room":"{HEX}","bytes":7,"records":3,"devices":2,"last_activity":1800000000,"account":"{HEX}","group":true}}]}}"#
        )
    );
    assert_eq!(
        Reply::Deleted { bytes: 9 }.to_line(),
        r#"{"ok":true,"bytes":9}"#
    );
    assert_eq!(
        settings_reply(InstanceSettings::default(), 0, None).to_line(),
        r#"{"ok":true,"settings":{"room_quota":2000000000,"total_quota":null,"login":"off","grace_days":30,"grace_end":null,"create_on_first_login":false},"effective_login":{"login":"off","off_because":null}}"#
    );
    let on = InstanceSettings {
        login: Login::Optional,
        create_on_first_login: true,
        ..InstanceSettings::default()
    };
    assert_eq!(
        settings_reply(on, 0, Some(vec!["kc".to_owned()])).to_line(),
        r#"{"ok":true,"settings":{"room_quota":2000000000,"total_quota":null,"login":"optional","grace_days":30,"grace_end":null,"create_on_first_login":true},"effective_login":{"login":"off","off_because":"no-provider"},"unreachable":["kc"]}"#
    );
    assert_eq!(
        Reply::Accounts(vec![AccountRow {
            account: HEX.to_owned(),
            provider: "kc".to_owned(),
            name: "marc".to_owned(),
            created: "2026-12-14".to_owned(),
            last_sign_in: "2026-12-14".to_owned(),
            admin: true,
            sessions: 2,
            status: "disabled".to_owned(),
            quota: Some(5_000_000_000),
        }])
        .to_line(),
        format!(
            r#"{{"ok":true,"accounts":[{{"account":"{HEX}","provider":"kc","name":"marc","created":"2026-12-14","last_sign_in":"2026-12-14","admin":true,"sessions":2,"status":"disabled","quota":5000000000}}]}}"#
        )
    );
    assert_eq!(
        Reply::Identities {
            login: Login::Optional,
            started: 5,
            rows: vec![IdentityRow {
                time: 9,
                provider: "kc".to_owned(),
                reference: "K7QD".to_owned(),
                reason: "no-account".to_owned(),
                name: "marc".to_owned(),
                subject: "s".to_owned(),
            }],
        }
        .to_line(),
        r#"{"ok":true,"login":"optional","started":5,"identities":[{"time":9,"provider":"kc","ref":"K7QD","reason":"no-account","name":"marc","subject":"s"}]}"#
    );
    assert_eq!(
        Reply::Error(ErrorWord::NoHttps).to_line(),
        r#"{"ok":false,"error":"no-https"}"#
    );
    assert_eq!(
        Reply::Error(ErrorWord::UnknownRoom).to_line(),
        r#"{"ok":false,"error":"unknown-room"}"#
    );
}

#[test]
fn replies_survive_their_own_line() {
    let off_because = Reply::Settings {
        settings: InstanceSettings {
            room_quota: Bytes(4_000_000),
            total_quota: Some(Bytes(8_000_000)),
            login: Login::Required,
            grace_days: 14,
            grace_end: Some(curvyo_account_core::UnixTime(1_799_798_400)),
            create_on_first_login: true,
        },
        effective: curvyo_account_core::Effective {
            login: Login::Off,
            off_because: Some(LoginOff::NoHttps),
        },
        unreachable: Some(vec!["a".to_owned(), "b".to_owned()]),
        rooms: Some(RoomCounts {
            total: 40,
            unlinked: 12,
            unlinked_bytes: 9,
        }),
    };
    for reply in [
        Reply::Deleted { bytes: 9 },
        settings_reply(InstanceSettings::default(), 1, None),
        off_because,
        Reply::Accounts(Vec::new()),
        Reply::Identities {
            login: Login::Off,
            started: 1,
            rows: Vec::new(),
        },
        Reply::Rooms(Vec::new()),
        Reply::Disabled {
            changed: true,
            account: HEX.to_owned(),
            name: "marc".to_owned(),
            rooms: vec![LinkedRoom {
                room: HEX.to_owned(),
                bytes: 1,
                last_write: 2,
                members: 3,
                online: 4,
                also_used_by: vec!["ben".to_owned()],
            }],
        },
        Reply::Enabled {
            changed: false,
            account: HEX.to_owned(),
            name: "marc".to_owned(),
        },
        Reply::Quota {
            account: HEX.to_owned(),
            name: "marc".to_owned(),
            quota: None,
        },
        Reply::Error(ErrorWord::UnknownAccount),
        Reply::Error(ErrorWord::NotRequired),
        Reply::Error(ErrorWord::DayInThePast),
        Reply::Error(ErrorWord::Store),
        Reply::Error(ErrorWord::NoProvider),
    ] {
        assert_eq!(Reply::parse(&reply.to_line()), Some(reply));
    }
    assert_eq!(Reply::parse("{"), None);
}
