//! yccg-cloud criterion 99 (plan E1.1, adrs.md §e.4): the server's log is `key=value` lines with
//! `time`, `level` and `event`; `log_level` cuts the lines below it; a room id is named at `debug`
//! only; no client address, secret, ticket, session, code or name of the run is in it at any level.
//!
//! One scripted run per level, in process: a server with the `OpenID` test provider, a sign-in by
//! an account whose name is a marker, a ticket, a room founded and deleted by its admin, and a
//! failed callback from a forwarded address (which the audit log keeps, the control).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_sync_core::{ClientFrame, RelayFrame, RoomId, TicketBytes};
use support::identity;
use support::oidc_cloud::{Cloud, Entry};
use support::oidc_provider::{CLIENT_SECRET, Provider, Who};
use support::raw_room::{Raw, ticket};

const ROOM: RoomId = RoomId([0x5e; 16]);
const NAME: &str = "LogMarkerName-e1q9";
const SUB: &str = "log-marker-sub-e1q9";
const FORWARDED: &str = "203.0.113.77";

/// The run at `level`; the log's text, the ticket's and session cookie's bytes as text.
async fn run(level: &str) -> (String, Vec<String>, String) {
    let provider = Provider::start().await;
    provider.script(|s| s.who = Who::new(SUB, NAME));
    let settings = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(0),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            UnixTime(0),
        )
        .unwrap();
    let config =
        format!("log_level = \"{level}\"\ntrusted_proxies = [\"127.0.0.1/32\", \"::1/128\"]\n");
    let mut cloud = Cloud::start_with(&[Entry::new("test", &provider)], &config, settings).await;
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let mut secrets: Vec<String> = browser.jar.values().cloned().collect();
    let (first, _) = ticket(&mut browser).await;
    if let ClientFrame::Ticket {
        ticket: TicketBytes(bytes),
    } = &first
    {
        secrets.push(hex(bytes));
    }
    let url = format!("ws://{}/", cloud.addr);
    let admin = identity(51);
    let mut raw = Raw::create(&url, Some(first), &admin, &[], ROOM).await;
    assert!(raw.admitted().await);
    raw.delete(&admin, ROOM).await;
    let _ = raw.until(|f| matches!(f, RelayFrame::Refused { .. })).await;
    let failed = browser
        .send(
            "GET",
            "/api/oidc/callback?state=bogus-state-e1q9&code=bogus-code-e1q9",
            &[("X-Forwarded-For", FORWARDED)],
            "",
        )
        .await;
    assert!(failed.status >= 300, "{}", failed.status);
    cloud.stop().await;
    let audit = cloud.audit();
    (cloud.log_text(), secrets, audit)
}

fn level_of(line: &str) -> &str {
    line.split(' ')
        .find_map(|f| f.strip_prefix("level="))
        .unwrap_or_else(|| panic!("no level: {line}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e1_99_the_log_is_key_value_cut_by_its_level_and_names_nothing_of_the_run() {
    let room_word = curvyo_sync_server_room_word();
    let mut counts = Vec::new();
    for (rank, level) in ["error", "warn", "info", "debug"].into_iter().enumerate() {
        let (log, secrets, audit) = run(level).await;
        let lines: Vec<&str> = log.lines().collect();
        for line in &lines {
            let mut fields = line.split(' ');
            let time = fields.next().unwrap();
            assert!(
                time.starts_with("time=20") && time.ends_with('Z') && time.len() == 25,
                "{line}"
            );
            assert!(fields.next().unwrap().starts_with("level="), "{line}");
            assert!(fields.next().unwrap().starts_with("event="), "{line}");
            let at = ["error", "warn", "info", "debug"]
                .iter()
                .position(|w| *w == level_of(line))
                .unwrap();
            assert!(at <= rank, "a {} line at {level}: {line}", level_of(line));
            if line.contains(&room_word) {
                assert_eq!(level_of(line), "debug", "a room id above debug: {line}");
            }
        }
        for needle in [NAME, SUB, CLIENT_SECRET, FORWARDED, "bogus-state-e1q9"]
            .into_iter()
            .chain(secrets.iter().map(String::as_str))
        {
            assert!(
                !log.contains(needle),
                "{needle} in the log at {level}:\n{log}"
            );
        }
        assert!(audit.contains(FORWARDED), "the audit log keeps the address");
        counts.push((lines.len(), lines.iter().any(|l| l.contains(&room_word))));
    }
    assert_eq!(counts[0].0, 0, "an error in a clean run");
    assert!(
        counts[1].0 <= counts[2].0 && counts[2].0 < counts[3].0,
        "{counts:?}"
    );
    assert!(counts[2].0 > 0);
    assert_eq!(
        counts.iter().map(|c| c.1).collect::<Vec<_>>(),
        [false, false, false, true],
        "the room id is named at debug only"
    );
}

/// The room's first 8 hex digits, as the `debug` lines name it.
fn curvyo_sync_server_room_word() -> String {
    hex(&ROOM.0[..4])
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}
