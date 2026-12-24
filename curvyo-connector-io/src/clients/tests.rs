//! The tests of `clients.json`.

use super::*;

fn time(secs: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(secs).unwrap()
}

#[test]
fn a_pairing_is_stored_as_a_hash_and_found_again() {
    let dir = tempfile::tempdir().unwrap();
    let clients = Clients::new(dir.path());
    assert_eq!(clients.list().unwrap(), Vec::new());
    let token = Token::generate().unwrap();
    clients
        .add(
            "Studio laptop",
            Role::Member,
            &token.sha256_hex(),
            time(1_700_000_000),
        )
        .unwrap();
    assert!(clients.accepts(&token.to_hex()).unwrap());
    assert!(
        !clients
            .accepts(&Token::generate().unwrap().to_hex())
            .unwrap()
    );
    assert!(!clients.accepts("not hex").unwrap());
    let text = fs::read_to_string(dir.path().join(CLIENTS_FILE)).unwrap();
    assert!(!text.contains(token.to_hex().as_str()));
    assert!(text.contains(&token.sha256_hex()));
}

/// S6-C1: a hook's record keeps its role through a new token, is marked in the file, and
/// an ordinary record has no mark.
#[test]
fn s6_c01_a_minted_hook_keeps_its_role_and_is_marked() {
    let dir = tempfile::tempdir().unwrap();
    let clients = Clients::new(dir.path());
    clients
        .mint_hook("dial", "hook-dial", &"aa".repeat(32), time(1))
        .unwrap();
    let first = clients.list().unwrap();
    assert_eq!(first[0].role, FileRole::Owner);
    assert_eq!(first[0].hook.as_deref(), Some("dial"));
    // The owner demotes it by hand; the next start's token keeps the role.
    let text = std::fs::read_to_string(dir.path().join(CLIENTS_FILE)).unwrap();
    std::fs::write(
        dir.path().join(CLIENTS_FILE),
        text.replace("\"owner\"", "\"member\""),
    )
    .unwrap();
    clients
        .mint_hook("dial", "hook-dial", &"bb".repeat(32), time(2))
        .unwrap();
    let again = clients.list().unwrap();
    assert_eq!((again.len(), again[0].role), (1, FileRole::Member));
    assert_eq!(again[0].token_sha256, "bb".repeat(32));
    clients
        .add("Laptop", Role::Owner, &"cc".repeat(32), time(3))
        .unwrap();
    let listed = clients.list().unwrap();
    assert_eq!(
        listed.iter().find(|c| c.name == "Laptop").unwrap().hook,
        None
    );
    assert!(clients.remove("hook-dial").unwrap());
}

#[test]
fn the_file_matches_its_golden_file() {
    let dir = tempfile::tempdir().unwrap();
    let clients = Clients::new(dir.path());
    clients
        .add(
            "Studio laptop",
            Role::Owner,
            &"ab".repeat(32),
            time(1_700_000_000),
        )
        .unwrap();
    clients
        .add(
            "Workshop tablet",
            Role::Member,
            &"cd".repeat(32),
            time(1_700_000_060),
        )
        .unwrap();
    let text = fs::read_to_string(dir.path().join(CLIENTS_FILE)).unwrap();
    // Format 3 since `specs/yccg-cloud` d1: the issue date beside the pairing date.
    let golden = include_str!("../../tests/fixtures/clients_v3.json");
    assert_eq!(text.trim_end(), golden.trim_end());
}

#[test]
fn pairing_again_under_a_name_replaces_and_revoke_removes() {
    let dir = tempfile::tempdir().unwrap();
    let clients = Clients::new(dir.path());
    let one = Token::generate().unwrap();
    let two = Token::generate().unwrap();
    clients
        .add("laptop", Role::Member, &one.sha256_hex(), time(1))
        .unwrap();
    clients
        .add("laptop", Role::Owner, &two.sha256_hex(), time(2))
        .unwrap();
    assert_eq!(clients.list().unwrap().len(), 1);
    assert!(!clients.accepts(&one.to_hex()).unwrap());
    assert!(clients.accepts(&two.to_hex()).unwrap());
    assert!(clients.remove("laptop").unwrap());
    assert!(!clients.remove("laptop").unwrap());
    assert!(!clients.accepts(&two.to_hex()).unwrap());
}

#[test]
fn a_damaged_file_is_an_error_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(CLIENTS_FILE), "{").unwrap();
    let error = Clients::new(dir.path()).list().unwrap_err().to_string();
    assert!(error.contains(CLIENTS_FILE), "{error}");
}

#[test]
fn a8_format_one_reads_as_members_and_is_written_as_format_three_on_the_next_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CLIENTS_FILE);
    fs::write(&path, include_str!("../../tests/fixtures/clients.json")).unwrap();
    let clients = Clients::new(dir.path());
    let list = clients.list().unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|c| c.role == FileRole::Member));
    // Reading changes nothing on disk.
    assert!(fs::read_to_string(&path).unwrap().contains("\"format\": 1"));
    clients.drop_owners().unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("\"format\": 1"));
    clients
        .add("Laptop", Role::Owner, &"ef".repeat(32), time(1_700_000_120))
        .unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"format\": 3"), "{text}");
    assert_eq!(text.matches("\"role\": \"member\"").count(), 2);
    assert_eq!(text.matches("\"role\": \"owner\"").count(), 1);
}

#[test]
fn a_newer_format_or_a_missing_role_in_format_two_is_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CLIENTS_FILE);
    fs::write(&path, r#"{"format":4,"clients":[]}"#).unwrap();
    let error = Clients::new(dir.path()).list().unwrap_err().to_string();
    assert!(error.contains("newer connector"), "{error}");
    fs::write(
        &path,
        r#"{"format":2,"clients":[{"name":"a","token_sha256":"ab","paired_at":"x"}]}"#,
    )
    .unwrap();
    assert!(Clients::new(dir.path()).list().is_err());
}

fn days_before(now: OffsetDateTime, days: i64) -> String {
    (now - time::Duration::days(days)).format(&Rfc3339).unwrap()
}

/// `specs/yccg-cloud` criterion 80 (iv): a format 2 file reads, and the upgrade gives every
/// token the first start's date and writes format 3.
#[test]
fn d1_a_format_two_file_is_upgraded_with_the_first_starts_date() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CLIENTS_FILE);
    fs::write(&path, include_str!("../../tests/fixtures/clients_v2.json")).unwrap();
    let clients = Clients::new(dir.path());
    assert!(clients.list().unwrap().iter().all(|c| c.issued.is_none()));
    let start = time(1_800_000_000);
    assert!(clients.upgrade(start).unwrap());
    let listed = clients.list().unwrap();
    assert!(
        listed
            .iter()
            .all(|c| c.issued.as_deref() == Some("2027-01-15T08:00:00Z"))
    );
    assert!(listed.iter().all(|c| c.paired_at.starts_with("2023-11-14")));
    assert!(fs::read_to_string(&path).unwrap().contains("\"format\": 3"));
    assert!(!clients.upgrade(start).unwrap());
}

/// Criterion 80 (i) and (iii): tokens issued 91, 46 and 10 days before the clock, and one
/// issued after it (a clock behind the date).
#[test]
fn d1_expiry_renewal_and_a_clock_behind_the_issue_date() {
    let dir = tempfile::tempdir().unwrap();
    let clients = Clients::new(dir.path());
    let now = time(1_800_000_000);
    let tokens: Vec<Token> = (0..4).map(|_| Token::generate().unwrap()).collect();
    let ages = [91, 46, 10, -400];
    let records: Vec<ClientRecord> = tokens
        .iter()
        .zip(ages)
        .enumerate()
        .map(|(i, (t, age))| ClientRecord {
            name: format!("c{i}"),
            role: FileRole::Member,
            token_sha256: t.sha256_hex(),
            paired_at: days_before(now, age),
            issued: Some(days_before(now, age)),
            next_sha256: None,
            next_issued: None,
            member: None,
            hook: None,
        })
        .collect();
    clients.save(records).unwrap();
    let login = |t: &Token| clients.login(&t.to_hex(), now).unwrap();
    assert_eq!(
        login(&tokens[0]),
        Login::Expired {
            name: "c0".to_owned()
        }
    );
    assert!(matches!(
        login(&tokens[1]),
        Login::Accepted { renew: true, .. }
    ));
    assert!(matches!(
        login(&tokens[2]),
        Login::Accepted { renew: false, .. }
    ));
    assert!(matches!(
        login(&tokens[3]),
        Login::Accepted { renew: false, .. }
    ));
    // The renewal: the old token works until the new one is used, then only the new one.
    let next = Token::generate().unwrap();
    clients.set_next("c1", &next.sha256_hex(), now).unwrap();
    assert!(matches!(
        login(&tokens[1]),
        Login::Accepted { renew: false, .. }
    ));
    assert!(matches!(login(&next), Login::Accepted { renew: false, .. }));
    assert_eq!(login(&tokens[1]), Login::Unknown);
    assert!(matches!(login(&next), Login::Accepted { .. }));
    // Rotation removes every token but a hook's.
    let removed = clients.remove_all().unwrap();
    assert_eq!(removed.len(), 4);
    assert_eq!(login(&next), Login::Unknown);
}

#[test]
fn a_setup_drops_left_over_owners_and_find_names_the_role() {
    let dir = tempfile::tempdir().unwrap();
    let clients = Clients::new(dir.path());
    let owner = Token::generate().unwrap();
    let member = Token::generate().unwrap();
    clients
        .add("Laptop", Role::Owner, &owner.sha256_hex(), time(1))
        .unwrap();
    clients
        .add("Phone", Role::Member, &member.sha256_hex(), time(2))
        .unwrap();
    let found = clients.find(&owner.to_hex()).unwrap().unwrap();
    assert_eq!(
        (found.name.as_str(), found.role),
        ("Laptop", FileRole::Owner)
    );
    clients.drop_owners().unwrap();
    assert_eq!(clients.find(&owner.to_hex()).unwrap(), None);
    assert_eq!(
        clients.find(&member.to_hex()).unwrap().unwrap().role,
        FileRole::Member
    );
}
