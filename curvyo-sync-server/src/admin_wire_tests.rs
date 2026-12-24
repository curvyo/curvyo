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
        connector: None,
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
            rooms: 3,
            bytes: 9,
        }])
        .to_line(),
        format!(
            r#"{{"ok":true,"accounts":[{{"account":"{HEX}","provider":"kc","name":"marc","created":"2026-12-14","last_sign_in":"2026-12-14","admin":true,"sessions":2,"status":"disabled","quota":5000000000,"rooms":3,"bytes":9}}]}}"#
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
                without_account: 2,
                connector: None,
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
        Reply::AccountRooms {
            account: HEX.to_owned(),
            name: "marc".to_owned(),
            rooms: Vec::new(),
            backups: vec![LinkedBackup {
                id: HEX.to_owned(),
                bytes: 140,
            }],
        },
        Reply::AccountDeleted {
            account: HEX.to_owned(),
            name: "marc".to_owned(),
            rooms: 3,
            bytes: 9,
            backups: 2,
            failed: 1,
        },
        Reply::Allowed {
            account: HEX.to_owned(),
            name: "marc".to_owned(),
            provider: "kc".to_owned(),
        },
        Reply::Error(ErrorWord::UnknownRef),
        Reply::Error(ErrorWord::Filtered),
        Reply::Error(ErrorWord::DisabledAccount),
        Reply::Error(ErrorWord::Full),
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

/// The requests of b2b: a dry run, a deletion and Allow, by the same one-line shapes.
#[test]
fn the_requests_of_deleting_an_account_and_of_allow_are_parsed_and_written() {
    let account = AccountId::parse(HEX).unwrap();
    let reference = curvyo_account_core::Reference::parse("k7qd").unwrap();
    for (line, request) in [
        (
            format!(r#"{{"command":"account-rooms","account":"{HEX}"}}"#),
            Request::AccountRooms(account),
        ),
        (
            format!(r#"{{"command":"account-delete","account":"{HEX}"}}"#),
            Request::AccountDelete(account),
        ),
        (
            r#"{"command":"allow","ref":"K7QD"}"#.to_owned(),
            Request::Allow(reference),
        ),
    ] {
        assert_eq!(Request::parse(&line), Ok(request));
        assert_eq!(Request::parse(&request.to_line()), Ok(request));
        assert!(!request.for_hub());
    }
    for bad in [
        r#"{"command":"allow","ref":"K7Q"}"#.to_owned(),
        r#"{"command":"allow","ref":"K7QD","more":1}"#.to_owned(),
        r#"{"command":"account-delete","account":"ab"}"#.to_owned(),
        format!(r#"{{"command":"account-delete","account":"{HEX}","confirm":"x"}}"#),
    ] {
        assert_eq!(Request::parse(&bad), Err(ErrorWord::Invalid), "{bad}");
    }
}

// b2b UX review M4: the lists come in pages, and a page is a reply the command can read.
mod pages {
    use super::*;
    use crate::admin_wire_pages::{
        ACCOUNT_ROW_MAX, ACCOUNTS_PAGE, REPLY_FRAME, REPLY_MAX, ROOM_ROW_MAX, ROOMS_PAGE,
        accounts_next, accounts_page, rooms_by_activity, rooms_page,
    };

    fn account(n: usize, name: String) -> AccountRow {
        AccountRow {
            account: format!("{n:032x}"),
            provider: "p".repeat(32),
            name,
            created: "2026-12-01".to_owned(),
            last_sign_in: "2026-12-10".to_owned(),
            admin: false,
            sessions: u64::MAX,
            status: "deleting".to_owned(),
            quota: Some(u64::MAX),
            rooms: u64::MAX,
            bytes: u64::MAX,
        }
    }

    fn room(n: usize, activity: u64) -> RoomRow {
        RoomRow {
            room: format!("{n:032x}"),
            bytes: u64::MAX,
            records: u64::MAX,
            devices: u64::MAX,
            last_activity: activity,
            account: Some("f".repeat(32)),
            group: false,
            connector: Some(ConnectorSeen::OnlineSince(u64::MAX)),
        }
    }

    /// The sizing rule: a worst-case row times the page plus the envelope is under what the
    /// command reads, and the worst-case rows really are under their stated maxima. The longest
    /// name is 64 characters in 255 bytes; every `"` or `\` in it is two bytes in the line.
    #[test]
    fn a_full_page_of_worst_case_rows_fits_the_reply_the_command_reads() {
        let quotes = account(1, "\"".repeat(64));
        let four_byte = account(1, "\u{1f642}".repeat(63) + "\"");
        for row in [&quotes, &four_byte] {
            let json = serde_json::to_string(row).unwrap();
            assert!(json.len() <= ACCOUNT_ROW_MAX, "{} bytes", json.len());
        }
        let page: Vec<AccountRow> = (0..ACCOUNTS_PAGE)
            .map(|n| account(n, quotes.name.clone()))
            .collect();
        let line = Reply::Accounts(page).to_line();
        assert!(
            line.len() + REPLY_FRAME <= REPLY_MAX,
            "{} bytes",
            line.len()
        );
        let json = serde_json::to_string(&room(1, u64::MAX)).unwrap();
        assert!(json.len() <= ROOM_ROW_MAX, "{} bytes", json.len());
        let page: Vec<RoomRow> = (0..ROOMS_PAGE).map(|n| room(n, u64::MAX)).collect();
        let line = Reply::Rooms(page).to_line();
        assert!(
            line.len() + REPLY_FRAME <= REPLY_MAX,
            "{} bytes",
            line.len()
        );
    }

    /// 10,000 accounts come in 20 pages that join to the list, none lost, none twice; a full
    /// last page ends with an empty one.
    #[test]
    fn accounts_come_in_pages_that_join_to_the_whole_list() {
        for total in [
            0,
            1,
            ACCOUNTS_PAGE - 1,
            ACCOUNTS_PAGE,
            ACCOUNTS_PAGE + 1,
            10_000,
        ] {
            let all: Vec<AccountRow> = (0..total).map(|n| account(n, "n".to_owned())).collect();
            let mut got: Vec<AccountRow> = Vec::new();
            let mut after = None;
            let mut requests = 0;
            loop {
                let page = accounts_page(all.clone(), after);
                requests += 1;
                assert!(page.len() <= ACCOUNTS_PAGE);
                let next = accounts_next(&page);
                got.extend(page);
                match next {
                    Some(cursor) => after = Some(cursor),
                    None => break,
                }
            }
            assert_eq!(got, all, "{total} accounts");
            assert_eq!(requests, total / ACCOUNTS_PAGE + 1, "{total} accounts");
        }
    }

    fn room_id(n: usize) -> RoomId {
        let mut bytes = [0u8; 16];
        bytes[14..].copy_from_slice(&u16::try_from(n).unwrap().to_be_bytes());
        RoomId(bytes)
    }

    /// Reads every page the way the command does (page size `page`), calling `between` after
    /// each page, and sorts by activity at the end.
    fn read_rooms(
        ids: &[RoomId],
        page: usize,
        activity: &std::cell::RefCell<std::collections::HashMap<RoomId, u64>>,
        mut between: impl FnMut(usize),
    ) -> Vec<RoomRow> {
        let mut got = Vec::new();
        let mut after = None;
        let mut pages = 0;
        loop {
            let rows = rooms_page(ids.to_vec(), after, page, |id| {
                let mut row = room(0, activity.borrow()[&id]);
                row.room = crate::store::room_hex(id);
                Some(row)
            });
            pages += 1;
            let full = rows.len() == page;
            let last = rows
                .last()
                .map(|r| crate::store::room_from_hex(&r.room).unwrap());
            got.extend(rows);
            between(pages);
            match (full, last) {
                (true, Some(room)) => after = Some(crate::admin_wire::RoomCursor { room }),
                _ => break,
            }
        }
        rooms_by_activity(&mut got);
        got
    }

    /// Pages are by room id, so a room written between two pages (its activity moves to the
    /// top) is listed exactly once, and the joined list is newest activity first (architect R1).
    #[test]
    fn a_room_whose_activity_changes_between_pages_is_listed_exactly_once() {
        let ids: Vec<RoomId> = (1..=25).map(room_id).collect();
        let activity = std::cell::RefCell::new(
            ids.iter()
                .enumerate()
                .map(|(n, id)| (*id, 1_000 + n as u64))
                .collect::<std::collections::HashMap<_, _>>(),
        );
        let got = read_rooms(&ids, 10, &activity, |pages| {
            // After every page the last room (not yet read on the first pages) is written to.
            if pages <= 2 {
                activity.borrow_mut().insert(ids[24], 9_000 + pages as u64);
                activity.borrow_mut().insert(ids[0], 8_000 + pages as u64);
            }
        });
        let mut listed: Vec<&str> = got.iter().map(|r| r.room.as_str()).collect();
        assert_eq!(listed.len(), 25);
        listed.sort_unstable();
        listed.dedup();
        assert_eq!(listed.len(), 25, "every room once");
        let activities: Vec<u64> = got.iter().map(|r| r.last_activity).collect();
        assert!(activities.windows(2).all(|w| w[0] >= w[1]), "newest first");
    }

    /// 2,500 rooms with equal activity in groups come in pages that join to the list in order.
    #[test]
    fn rooms_come_in_pages_that_join_to_the_whole_list_in_order() {
        let ids: Vec<RoomId> = (1..=2_500).map(room_id).collect();
        let activity = std::cell::RefCell::new(
            ids.iter()
                .enumerate()
                .map(|(n, id)| (*id, 1_000 - (n as u64 / 7)))
                .collect::<std::collections::HashMap<_, _>>(),
        );
        let got = read_rooms(&ids, ROOMS_PAGE, &activity, |_| {});
        assert_eq!(got.len(), 2_500);
        let mut want = got.clone();
        rooms_by_activity(&mut want);
        assert_eq!(got, want);
    }

    /// Only the rows of the page are read (the file times cost three `stat`s a room).
    #[test]
    fn a_rooms_page_reads_only_its_own_rows() {
        let ids: Vec<RoomId> = (1..=50).map(room_id).collect();
        let mut read = 0;
        let rows = rooms_page(ids, None, 10, |id| {
            read += 1;
            let mut row = room(0, 1);
            row.room = crate::store::room_hex(id);
            Some(row)
        });
        assert_eq!((rows.len(), read), (10, 10));
    }

    #[test]
    fn the_page_requests_survive_their_own_line_and_a_bad_cursor_is_invalid() {
        let accounts = Request::AccountsAfter(crate::admin_wire::AccountCursor {
            created: curvyo_account_core::Day::parse("2026-12-01").unwrap(),
            account: AccountId([0xab; 16]),
        });
        let rooms = Request::RoomsAfter(crate::admin_wire::RoomCursor { room: ROOM });
        for request in [accounts, rooms] {
            assert_eq!(Request::parse(&request.to_line()), Ok(request));
        }
        assert!(rooms.for_hub() && !accounts.for_hub());
        for bad in [
            r#"{"command":"accounts","after":"x"}"#,
            r#"{"command":"accounts","after":{"created":"2026-12-01"}}"#,
            r#"{"command":"accounts","after":{"created":"soon","account":"ab"}}"#,
            r#"{"command":"rooms","after":{"last_activity":1,"room":"00"}}"#,
            r#"{"command":"rooms","after":{"room":"00"}}"#,
            r#"{"command":"rooms","extra":1}"#,
        ] {
            assert_eq!(Request::parse(bad), Err(ErrorWord::Invalid), "{bad}");
        }
    }
}
