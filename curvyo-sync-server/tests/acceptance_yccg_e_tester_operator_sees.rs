//! Tester acceptance test for `specs/yccg-cloud` criterion 108 (adrs.md §e.11), written from the
//! specification alone: one scripted run with markers (an account name, a provider subject, a
//! name inside a shared document, a client secret and a scrape token), then a table-driven search
//! of the data directory, the log, a metrics scrape and every admin listing. A hit that is not an
//! allowed row of the table fails with the place and the offset; the table's own words are read
//! from `docs/guides/cloud-operations.md` so the documentation cannot drift from the test.
//!
//! Not in the run (reported to the lead): a simulated connector with a channel carrying a marker
//! job (criterion 70 is covered by `d3_marker_run_yccg` in `curvyo-connector-server`).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::RoomId;
use support::oidc_cloud::{Cloud, Entry, http};
use support::oidc_provider::{CLIENT_SECRET, Provider, Who};
use support::raw_room::{Raw, ticket};
use support::{Device, admin_cli, identity};

const DOC_MARKER: &str = "OpSeesDocNameMarker-108a";
const ACCOUNT_NAME: &str = "OpSeesAccountMarker-108b";
const SUB: &str = "op-sees-subject-108c";
const SCRAPE_TOKEN: &str = "op-sees-scrape-token-108d";
const LINKED: RoomId = RoomId([0xa1; 16]);
const SHARED: RoomId = RoomId([0xb2; 16]);

/// Where a hit was found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// A file or file name inside `accounts/`.
    AccountsFiles,
    /// Any other file or file name of the data directory.
    OtherDataFiles,
    /// The server's log at the default level.
    Log,
    /// A metrics scrape.
    Metrics,
    /// An admin listing.
    Admin,
}

/// One row of the allowed table: a needle and the places where the operator may find it.
struct Row {
    what: &'static str,
    needle: String,
    allowed: &'static [Place],
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn rect() -> RectBounds {
    RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            files(&entry.path(), out);
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The guide's table of what the operator sees, the left column in lower case.
fn guide_sees() -> String {
    let guide = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/guides/cloud-operations.md"),
    )
    .unwrap();
    let section = guide
        .split("## What the operator can and cannot see")
        .nth(1)
        .expect("the guide has the operator table");
    let table: Vec<&str> = section
        .lines()
        .skip_while(|l| !l.starts_with('|'))
        .take_while(|l| l.starts_with('|'))
        .collect();
    assert!(table.len() >= 4, "a table with rows: {table:?}");
    table
        .iter()
        .skip(2)
        .filter_map(|row| row.trim_start_matches('|').split('|').next())
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn operator_sees_only_the_rows_of_the_table() {
    let provider = Provider::start().await;
    provider.script(|s| s.who = Who::new(SUB, ACCOUNT_NAME));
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
    let files_dir = tempfile::tempdir().unwrap();
    let token_file = files_dir.path().join("token");
    std::fs::write(&token_file, format!("{SCRAPE_TOKEN}\n")).unwrap();
    let config = format!(
        "public_url = \"https://cloud.test\"\ntrusted_proxies = [\"127.0.0.1/32\"]\ndiscovery = false\n[metrics]\nlisten = \"127.0.0.1:0\"\ntoken_file = \"{}\"\n",
        token_file.display()
    );
    let mut cloud = Cloud::start_with(&[Entry::new("test", &provider)], &config, settings).await;
    let url = format!("ws://{}/", cloud.addr);

    // An account signs in; its room is founded with a ticket, so it is linked to the account.
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let (first, _) = ticket(&mut browser).await;
    let admin = identity(61);
    let mut linked = Raw::create(&url, Some(first), &admin, &[], LINKED).await;
    assert!(linked.admitted().await);

    // A device shares a document whose node carries the marker in a second room.
    let doc = Document::new(100);
    let node = doc.create_rect(rect());
    doc.rename_node(node, DOC_MARKER).unwrap();
    let mut device = Device::share(62, &url, SHARED, doc);
    support::run_until(
        &mut [&mut device],
        std::time::Duration::from_secs(10),
        |d| d[0].is_online(),
    )
    .await
    .expect("the device is online");
    device.edit(|d| {
        let _ = d.create_rect(rect());
    });
    for _ in 0..60 {
        device.step().await;
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    // The operator's views.
    let data = cloud.data();
    let mut admin_out = String::new();
    for words in ["rooms", "accounts", "settings", "identities"] {
        let (code, out, err) = admin_cli::command(&data, words).await;
        assert_eq!(code, 0, "admin {words}: {err}");
        admin_out.push_str(&out);
        admin_out.push('\n');
    }
    let metrics_at = cloud.server.as_ref().unwrap().metrics_addr().unwrap();
    let bearer = format!("Bearer {SCRAPE_TOKEN}");
    let scrape = http(
        metrics_at,
        "GET",
        "/metrics",
        &[("Authorization", bearer.as_str())],
        "",
    )
    .await;
    assert_eq!(scrape.status, 200);
    cloud.stop().await;

    // Every place with its bytes.
    let mut places: Vec<(Place, String, Vec<u8>)> = Vec::new();
    let mut all = Vec::new();
    files(&data, &mut all);
    for path in all {
        let rel = path.strip_prefix(&data).unwrap().display().to_string();
        let place = if rel.starts_with("accounts") {
            Place::AccountsFiles
        } else {
            Place::OtherDataFiles
        };
        places.push((place, format!("name of {rel}"), rel.clone().into_bytes()));
        places.push((place, rel, std::fs::read(&path).unwrap()));
    }
    places.push((Place::Log, "log".into(), cloud.log_text().into_bytes()));
    places.push((Place::Metrics, "metrics".into(), scrape.body.into_bytes()));
    places.push((
        Place::Admin,
        "admin listings".into(),
        admin_out.into_bytes(),
    ));

    let rows = [
        Row {
            what: "a name inside a document (sealed)",
            needle: DOC_MARKER.into(),
            allowed: &[],
        },
        Row {
            what: "the account's display name",
            needle: ACCOUNT_NAME.into(),
            allowed: &[Place::AccountsFiles, Place::Admin],
        },
        Row {
            what: "the provider's subject",
            needle: SUB.into(),
            allowed: &[Place::AccountsFiles],
        },
        Row {
            what: "the client secret",
            needle: CLIENT_SECRET.into(),
            allowed: &[],
        },
        Row {
            what: "the scrape token",
            needle: SCRAPE_TOKEN.into(),
            allowed: &[],
        },
        Row {
            what: "the account's linked room id",
            needle: hex(&LINKED.0),
            allowed: &[Place::AccountsFiles, Place::OtherDataFiles, Place::Admin],
        },
        Row {
            what: "the shared room id",
            needle: hex(&SHARED.0),
            allowed: &[Place::OtherDataFiles, Place::Admin],
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        // The control: the admin listing shows the account and the room ids, so the search is real.
        for (place, name, bytes) in &places {
            if let Some(offset) = find(bytes, row.needle.as_bytes())
                && !row.allowed.contains(place)
            {
                failures.push(format!(
                    "{} found in {name} ({place:?}) at offset {offset}, not an allowed row",
                    row.what
                ));
            }
        }
    }
    let admin_text = String::from_utf8_lossy(&places.last().unwrap().2).into_owned();
    assert!(
        admin_text.contains(ACCOUNT_NAME) && admin_text.contains(&hex(&LINKED.0)),
        "control: admin rooms shows the account name and the room id:\n{admin_text}"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    // The table in the guide names what the test allows: room ids, sizes, times, counts and the
    // account names with the account-to-room link (criterion 108's own list).
    let sees = guide_sees();
    for word in ["room ids", "sizes", "times", "counts"] {
        assert!(
            sees.contains(word),
            "the guide's table lacks {word:?}:\n{sees}"
        );
    }
    assert!(
        sees.contains("account name") || sees.contains("display name of the account"),
        "criterion 108: the operator table lists the account names and the account to room link; the guide's table does not:\n{sees}"
    );
}
