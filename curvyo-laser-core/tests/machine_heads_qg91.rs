//! `specs/qg91-machine-heads` slice 1 in the page copy and the job's limit: the copy keys `heads`
//! and `active_head` (criteria 8, 9, 10), the effective feed limit (criteria 4, 12) and
//! "Differs from profile" (criterion 8).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::DocumentSize;
use curvyo_laser_core::{
    FeedRate, Head, MachineProfile, OpticalPower, ProfileCopy, differs, new_record_id, read_copy,
    write_copy,
};
use serde_json::{Value, json};

fn head(n: u8, name: &str, watts: Option<u32>, feed: Option<u64>) -> Head {
    Head {
        id: new_record_id([n; 16]),
        name: name.to_owned(),
        optical_power: watts.and_then(|tenths| OpticalPower::from_tenths(tenths * 10)),
        max_feed: feed.and_then(FeedRate::new),
        spot: None,
    }
}

/// The Ortur LM3 of the spec's criterion 3: 40 W and 20 W at 18,000, a 10 W with no feed.
fn lm3() -> MachineProfile {
    let mut profile = MachineProfile::generic_laser();
    "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f".clone_into(&mut profile.id);
    "Ortur LM3".clone_into(&mut profile.values.name);
    profile.values.max_feed = FeedRate::new(24_000).unwrap();
    profile.values.heads = vec![
        head(1, "LU3-40A 40 W", Some(40), Some(18_000)),
        head(2, "LU3-40A 20 W", Some(20), Some(18_000)),
        head(3, "Laser 10 W", Some(10), None),
    ];
    profile
}

fn page_of(profile: &MachineProfile) -> DocumentSize {
    profile.work_area
}

/// Criterion 10: a machine without heads stores exactly the keys it stored before.
#[test]
fn a_copy_without_heads_stores_neither_key() {
    let copy = ProfileCopy::of(&MachineProfile::generic_laser());
    let map = write_copy(&copy);
    assert!(!map.contains_key("heads") && !map.contains_key("active_head"));
    let read = read_copy(Some(&map), None);
    assert_eq!((read.copy, read.heads_damaged), (copy, 0));
}

/// Criteria 3, 10: the heads and the pick round-trip, the second head active.
#[test]
fn heads_and_the_active_head_round_trip_in_the_copy() {
    let profile = lm3();
    let mut copy = ProfileCopy::of(&profile);
    copy.active_head = Some(profile.values.heads[1].id.clone());
    let map = write_copy(&copy);
    assert_eq!(map["heads"].as_array().unwrap().len(), 3);
    assert_eq!(map["active_head"], profile.values.heads[1].id.as_str());
    let read = read_copy(Some(&map), None);
    assert_eq!(read.copy, copy);
    assert_eq!(read.damaged_values(), 0);
    assert_eq!(read.copy.active().unwrap().name, "LU3-40A 20 W");
}

/// Criterion 4: the job's limit is the active head's feed, capped at the machine's; an empty feed
/// is the machine's. The pick lives in the copy, so a page keeps its own.
#[test]
fn the_copy_runs_with_its_active_heads_limit() {
    let profile = lm3();
    let mut copy = ProfileCopy::of(&profile);
    assert_eq!(
        copy.effective().max_feed.get(),
        18_000,
        "the first head is the default"
    );
    copy.active_head = Some(profile.values.heads[2].id.clone());
    assert_eq!(
        copy.effective().max_feed.get(),
        24_000,
        "empty feed: the machine's"
    );
    assert_eq!(copy.values.max_feed.get(), 24_000);
    let mut slow = ProfileCopy::of(&profile);
    slow.values.max_feed = FeedRate::new(12_000).unwrap();
    assert_eq!(
        slow.effective().max_feed.get(),
        12_000,
        "never faster than the machine"
    );
}

/// Criterion 9: a pick that names no head reads as the first head, counted; nothing is lost.
#[test]
fn an_unknown_active_head_reads_as_the_first_and_is_counted() {
    let profile = lm3();
    let mut map = write_copy(&ProfileCopy::of(&profile));
    map.insert("active_head".to_owned(), json!("gone"));
    let read = read_copy(Some(&map), None);
    assert_eq!(read.copy.active_head, None);
    assert_eq!(read.copy.active().unwrap().name, "LU3-40A 40 W");
    assert_eq!(read.heads_damaged, 1);
    assert_eq!(read.copy.values.heads.len(), 3);
    // With no heads at all the pick is ignored.
    let mut bare = write_copy(&ProfileCopy::of(&MachineProfile::generic_laser()));
    bare.insert("active_head".to_owned(), json!("gone"));
    assert_eq!(read_copy(Some(&bare), None).heads_damaged, 0);
}

/// Criterion 10, the damaged golden's cases: a head whose power is text reads with no power, the
/// rest of the head and the other heads stay.
#[test]
fn a_damaged_head_value_reads_empty_and_is_counted() {
    let profile = lm3();
    let mut map = write_copy(&ProfileCopy::of(&profile));
    let mut heads: Value = map["heads"].clone();
    heads[0]["optical_power_w"] = json!("40 W");
    heads[1]["name"] = json!("");
    map.insert("heads".to_owned(), heads);
    let read = read_copy(Some(&map), None);
    let names: Vec<&str> = read
        .copy
        .values
        .heads
        .iter()
        .map(|h| h.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["LU3-40A 40 W", "Laser 10 W"],
        "an unreadable head is skipped"
    );
    assert_eq!(read.copy.values.heads[0].optical_power, None);
    assert_eq!(
        read.copy.values.heads[0].max_feed.map(FeedRate::get),
        Some(18_000)
    );
    assert_eq!(read.heads_damaged, 2);
}

/// Criterion 8: "Differs from profile" compares the heads exactly and never the pick.
#[test]
fn differs_compares_the_heads_and_not_the_pick() {
    let profile = lm3();
    let mut copy = ProfileCopy::of(&profile);
    copy.active_head = Some(profile.values.heads[2].id.clone());
    assert!(
        !differs(&copy, page_of(&profile), &profile),
        "a pick is a page choice"
    );
    let mut edited = profile.clone();
    edited.values.heads[0].max_feed = FeedRate::new(15_000);
    assert!(differs(&copy, page_of(&edited), &edited), "a changed feed");
    let mut fewer = profile.clone();
    fewer.values.heads.remove(2);
    assert!(differs(&copy, page_of(&fewer), &fewer), "a deleted head");
}

/// Criterion 8: Update and Reset keep the pick while its head is still there, else the first.
#[test]
fn update_keeps_the_pick_while_its_head_exists() {
    let profile = lm3();
    let mut copy = ProfileCopy::of(&profile);
    copy.active_head = Some(profile.values.heads[1].id.clone());
    let kept = ProfileCopy::of_keeping(&profile, &copy);
    assert_eq!(kept.active_head, copy.active_head);
    let mut gone = profile.clone();
    gone.values.heads.remove(1);
    let first = ProfileCopy::of_keeping(&gone, &copy);
    assert_eq!(first.active_head, None);
    assert_eq!(first.active().unwrap().name, "LU3-40A 40 W");
    let mut none = profile;
    none.values.heads.clear();
    let bare = ProfileCopy::of_keeping(&none, &copy);
    assert!(bare.active().is_none() && !write_copy(&bare).contains_key("active_head"));
    assert_eq!(
        bare.effective().max_feed.get(),
        24_000,
        "no heads: today's behaviour"
    );
}

fn golden_pages(name: &str) -> Vec<curvyo_laser_core::CopyRead> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-document-core/tests/fixtures")
        .join(name);
    let document = curvyo_document_core::unpack(2, &std::fs::read(path).unwrap()).unwrap();
    document
        .manufacturings()
        .iter()
        .map(|m| read_copy(m.profile.as_ref(), None))
        .collect()
}

/// Criterion 10: the golden of the same build reads with its three heads and the second active,
/// the page without heads reads none; the damaged golden reads what it can and counts the rest.
#[test]
fn the_goldens_of_format_110_read_as_their_pages_say() {
    let pages = golden_pages("laser_heads_v110.curvyo");
    let names: Vec<&str> = pages[0]
        .copy
        .values
        .heads
        .iter()
        .map(|h| h.name.as_str())
        .collect();
    assert_eq!(names, ["LU3-40A 40 W", "LU3-40A 20 W", "Laser 10 W"]);
    assert_eq!(pages[0].copy.active().unwrap().name, "LU3-40A 20 W");
    // The golden's machine is 6,000 mm/min, so the head's 18,000 is capped at it.
    assert_eq!(pages[0].copy.effective().max_feed.get(), 6_000);
    assert!(pages[1].copy.values.heads.is_empty() && pages[1].heads_damaged == 0);

    let damaged = golden_pages("laser_heads_damaged_v110.curvyo");
    assert_eq!(
        damaged[0].copy.values.heads[0].optical_power, None,
        "the text power"
    );
    assert_eq!(damaged[0].heads_damaged, 1);
    assert_eq!(
        damaged[1].copy.active().unwrap().name,
        "LU3-40A 40 W",
        "unknown pick: first"
    );
    assert_eq!(damaged[1].heads_damaged, 1);
    assert_eq!(damaged[2].copy.values.heads, []);
    assert_eq!(damaged[2].heads_damaged, 1);
}
