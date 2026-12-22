//! Independent tester cases for `specs/crx6-connector-three-ways` slice 4, criteria 20, 21 and 23
//! below the wire: the TXT record of a maintenance connector and of a configured one, and the
//! reading of the `setup` mark. Written from the spec before the implementation was read.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_core::dns_sd::{read_txt, txt_records, txt_strings};

fn keys(strings: &[Vec<u8>]) -> Vec<String> {
    strings
        .iter()
        .map(|s| String::from_utf8(s.clone()).unwrap())
        .collect()
}

fn texts(list: &[&str]) -> Vec<Vec<u8>> {
    list.iter().map(|s| s.as_bytes().to_vec()).collect()
}

/// Criterion 20: a connector in maintenance mode announces exactly `name`, `proto`, `txtvers`
/// and `setup=open`, nothing else.
#[test]
fn criterion_20_setup_open_record_has_exactly_four_keys() {
    let strings = txt_strings("workshop-pi", 1, true);
    let mut got = keys(&strings);
    got.sort();
    let mut want = vec![
        "txtvers=1".to_owned(),
        "proto=1".to_owned(),
        "name=workshop-pi".to_owned(),
        "setup=open".to_owned(),
    ];
    want.sort();
    assert_eq!(got, want);

    let records = txt_records("workshop-pi", 1, true);
    let names: Vec<&str> = records.iter().map(|(k, _)| *k).collect();
    assert_eq!(names.len(), 4, "{names:?}");
    for key in ["name", "proto", "txtvers", "setup"] {
        assert!(names.contains(&key), "{key} missing from {names:?}");
    }
    assert!(
        records.iter().any(|(k, v)| *k == "setup" && v == "open"),
        "{records:?}"
    );
}

/// Criterion 21: a configured connector's TXT is the `0173` record, with no `setup` key at all.
#[test]
fn criterion_21_configured_record_is_byte_identical_to_0173() {
    let strings = txt_strings("workshop-laser", 1, false);
    assert_eq!(
        strings,
        texts(&["txtvers=1", "proto=1", "name=workshop-laser"]),
        "the configured record must be byte for byte the 0173 record"
    );
    assert!(
        !keys(&strings).iter().any(|s| s.starts_with("setup")),
        "no setup key once configured"
    );
    let records = txt_records("workshop-laser", 1, false);
    assert!(records.iter().all(|(k, _)| *k != "setup"), "{records:?}");
}

/// Criterion 20 and 21: the mark is an open/closed switch; the record with the mark is the
/// configured record plus exactly `setup=open`, in the same order.
#[test]
fn criterion_20_mark_is_only_an_appended_pair() {
    let open = keys(&txt_strings("n", 1, true));
    let closed = keys(&txt_strings("n", 1, false));
    assert_eq!(&open[..closed.len()], &closed[..]);
    assert_eq!(open.len(), closed.len() + 1);
    assert_eq!(open.last().unwrap(), "setup=open");
}

/// Criterion 23 (reading): `setup=open` alone is the mark. Any other value, a different key or
/// no key reads as configured.
#[test]
fn criterion_23_only_exact_setup_open_is_the_mark() {
    let open = read_txt(&texts(&["txtvers=1", "proto=1", "name=pi", "setup=open"]));
    assert!(open.setup_open);
    assert_eq!(open.name.as_deref(), Some("pi"));
    assert_eq!(open.proto, 1);

    for strings in [
        texts(&["txtvers=1", "proto=1", "name=pi"]),
        texts(&["txtvers=1", "proto=1", "name=pi", "setup=closed"]),
        texts(&["txtvers=1", "proto=1", "name=pi", "setup=OPEN"]),
        texts(&["txtvers=1", "proto=1", "name=pi", "setup="]),
        texts(&["txtvers=1", "proto=1", "name=pi", "setup"]),
        texts(&["txtvers=1", "proto=1", "name=pi", "setup=open=yes"]),
        texts(&["txtvers=1", "proto=1", "name=pi", "x-setup=open"]),
    ] {
        let read = read_txt(&strings);
        assert!(!read.setup_open, "{strings:?} must not read as the mark");
        assert_eq!(read.name.as_deref(), Some("pi"));
    }
}

/// Criterion 23 edge: unknown keys are ignored, in any position, and never change name, proto
/// or the mark.
#[test]
fn unknown_keys_are_ignored() {
    let read = read_txt(&texts(&[
        "future=whatever",
        "name=workshop-pi",
        "zz",
        "setup=open",
        "proto=1",
        "txtvers=9",
        "=",
    ]));
    assert_eq!(read.name.as_deref(), Some("workshop-pi"));
    assert_eq!(read.proto, 1);
    assert!(read.setup_open);

    let bare = read_txt(&texts(&["foo=bar", "baz=open"]));
    assert!(!bare.setup_open);
    assert_eq!(bare.name, None);
    assert_eq!(bare.proto, 0, "a missing proto reads as 0");
}

/// Criterion 23 edge: an empty record reads as configured with no name and proto 0.
#[test]
fn empty_record_reads_as_unmarked() {
    let read = read_txt(&[]);
    assert!(!read.setup_open);
    assert_eq!(read.name, None);
    assert_eq!(read.proto, 0);
}

/// Criterion 20 edge: a host name whose label is long is cut, and the mark survives the cut.
#[test]
fn long_host_name_keeps_the_mark() {
    let long = "h".repeat(200);
    let strings = txt_strings(&long, 1, true);
    let read = read_txt(&strings);
    assert!(read.setup_open, "the mark must survive a long name");
    assert_eq!(read.proto, 1);
}
