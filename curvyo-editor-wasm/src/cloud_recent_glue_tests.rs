//! The page's strings of a cloud section's Recent (`specs/yccg-cloud` c3, ux-notes 21.1, 21.2):
//! which entries a section shows and how they are named (criteria 49 c, 63, 66).

use std::collections::BTreeMap;

use curvyo_document_core::{RecentEntry, UnixMillis};

use super::cloud_recent_glue::{self as page, RECENT_SHOWN, SectionWorkspace};

const W1: [u8; 16] = [0x11; 16];
const W2: [u8; 16] = [0x22; 16];
const FRIEND: [u8; 16] = [0x33; 16];

fn entry(n: u8, workspace: [u8; 16]) -> RecentEntry {
    RecentEntry {
        document: [n; 16],
        workspace,
        at: UnixMillis::new(1_000 - i64::from(n)),
        name: format!("Doc {n}"),
        folders: vec!["Sides".to_owned()],
    }
}

fn section(ids: &[[u8; 16]]) -> Vec<SectionWorkspace> {
    ids.iter()
        .map(|id| SectionWorkspace {
            id: *id,
            name: format!("WS {}", id[0]),
        })
        .collect()
}

/// Criterion 66: a section shows only entries whose workspace is one of its rows; entries of
/// a workspace on another cloud, switched off or not reachable (no row) are hidden, and the
/// next one moves up.
#[test]
fn a_section_shows_only_its_workspaces_entries() {
    let entries = vec![entry(1, W1), entry(2, FRIEND), entry(3, W2)];
    let shown = page::shown(&entries, &section(&[W1, W2]), &BTreeMap::new());
    let documents: Vec<u8> = shown.iter().map(|s| s.entry.document[0]).collect();
    assert_eq!(documents, vec![1, 3]);
    assert_eq!(shown[1].workspace_name, "WS 34");
}

/// Criterion 49 c: at most 12 shown.
#[test]
fn at_most_twelve_are_shown() {
    let entries: Vec<RecentEntry> = (1..=20).map(|n| entry(n, W1)).collect();
    let shown = page::shown(&entries, &section(&[W1]), &BTreeMap::new());
    assert_eq!(shown.len(), RECENT_SHOWN);
    assert_eq!(shown[0].entry.document[0], 1);
}

/// ux-notes 21.1: without a held list the entry's own name and folders name the row; a held
/// list's path wins, and a document it lacks is hidden (deleted or moved out elsewhere).
#[test]
fn a_held_list_names_the_row_and_hides_what_it_lacks() {
    let entries = vec![entry(1, W1), entry(2, W1), entry(3, W2)];
    let mut held = BTreeMap::new();
    held.insert(
        W1,
        BTreeMap::from([([1; 16], vec!["Top".to_owned(), "Renamed".to_owned()])]),
    );
    let shown = page::shown(&entries, &section(&[W1, W2]), &held);
    assert_eq!(shown.len(), 2, "document 2 is gone from W1's held list");
    assert_eq!(shown[0].name, "Renamed");
    assert_eq!(shown[0].folders, vec!["Top".to_owned()]);
    assert_eq!(shown[1].name, "Doc 3");
    assert_eq!(shown[1].folders, vec!["Sides".to_owned()]);
}

/// The page's words for a row state, and every key it asks for.
#[test]
fn the_words_the_page_asks_for() {
    assert_eq!(
        page::row_name("Lid", "Box job", "receiving"),
        "Lid, Box job, receiving"
    );
    assert_eq!(page::row_name("Lid", "Box job", ""), "Lid, Box job");
    for key in [
        "heading",
        "clear",
        "clear-tooltip",
        "keep",
        "keep-tooltip",
        "workspaces-caption",
        "cancel",
    ] {
        assert_ne!(page::text(key), "", "{key}");
    }
    assert_eq!(page::text("nope"), "");
}
