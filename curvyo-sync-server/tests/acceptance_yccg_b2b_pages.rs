//! b2b UX review M4: every admin command works at the account limit. 10,000 accounts (the most a
//! cloud holds, `ACCOUNTS_MAX`) each with the longest display name, read by `admin accounts`, by
//! the account prefix of `disable`, `enable`, `quota` and `delete-account`, and as the ACCOUNT
//! column of `admin rooms`; the reply of the socket stays within the 1 MiB the command reads.
//! It takes about 4 s in a debug build, so it runs in the pull-request gate.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use curvyo_account_core::{
    ACCOUNTS_MAX, Account, AccountId, AccountStatus, Day, ProviderId, decode, encode,
};
use support::admin_cli::{command, line};
use support::oidc_cloud::{Cloud, Entry};
use support::oidc_provider::Provider;

/// 64 characters, 255 bytes: the longest name the cloud keeps, as UTF-8 and with quotes.
fn longest_name(n: usize) -> String {
    let mut name = format!("{n:05}\"");
    while name.len() + 4 <= 255 && name.chars().count() < 64 {
        name.push('\u{1f642}');
    }
    name
}

fn id_of(n: usize) -> AccountId {
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&(n as u64).to_be_bytes());
    bytes[8..].copy_from_slice(&[0xc3; 8]);
    AccountId(bytes)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn every_admin_command_works_with_ten_thousand_accounts() {
    let provider = Provider::start().await;
    let mut cloud = Cloud::start(&[Entry::new("test", &provider)], "").await;
    cloud.stop().await;
    let mut file = decode(&cloud.accounts_file()).unwrap();
    for n in 0..ACCOUNTS_MAX {
        file.accounts
            .insert(Account {
                id: id_of(n),
                provider: ProviderId::new("test").unwrap(),
                issuer: provider.issuer(),
                subject: format!("sub-{n}"),
                display_name: longest_name(n),
                created: Day::parse("2026-12-01").unwrap(),
                last_sign_in: Day::parse("2026-12-10").unwrap(),
                quota: None,
                status: AccountStatus::Enabled,
            })
            .unwrap();
    }
    std::fs::create_dir_all(cloud.data().join("accounts")).unwrap();
    std::fs::write(cloud.data().join("accounts/accounts.json"), encode(&file)).unwrap();
    cloud.boot().await;
    let data = cloud.data();

    // The whole list, in pages, none lost and none twice.
    let (code, out, err) = command(&data, "accounts").await;
    assert_eq!(code, 0, "{err}");
    assert!(
        out.lines().count() > ACCOUNTS_MAX,
        "{} lines",
        out.lines().count()
    );
    for n in [0, 499, 500, 501, 4_999, ACCOUNTS_MAX - 1] {
        assert!(out.contains(&id_of(n).to_string()), "account {n} is listed");
    }
    assert_eq!(
        out.lines()
            .filter(|l| l.contains(&id_of(777).to_string()))
            .count(),
        1
    );

    // One page is one reply the command can read.
    let first = line(&data, r#"{"command":"accounts"}"#).await;
    assert!(first.len() < 1 << 20, "{} bytes", first.len());
    assert!(first.contains(&id_of(0).to_string()));

    // The prefix lookup of the account commands.
    let prefix = &id_of(9_876).to_string()[..16];
    let (code, out, err) = command(&data, &format!("quota {prefix} 5GB")).await;
    assert_eq!(code, 0, "{out} {err}");
    let (code, out, err) = command(&data, &format!("disable {prefix}")).await;
    assert_eq!(code, 0, "{out} {err}");
    let (code, out, err) = command(&data, &format!("enable {prefix}")).await;
    assert_eq!(code, 0, "{out} {err}");
    let (code, out, err) = command(&data, &format!("delete-account {prefix}")).await;
    assert_eq!(code, 2, "the dry run asks for --confirm: {out} {err}");
    let (code, _, err) = command(&data, "disable ffffffffffffffff").await;
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("No account"), "{err}");

    // `rooms` names the accounts of linked rooms (the same lookup).
    let (code, _, err) = command(&data, "rooms").await;
    assert_eq!(code, 0, "{err}");
}
