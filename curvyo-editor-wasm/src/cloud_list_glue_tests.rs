//! The page's strings of the File tab's cloud sections (`specs/yccg-cloud` c1): what a row says
//! of a summary that lacks values, the verdict and refusal words, and every key the page asks
//! for.

use super::cloud_list_glue as page;

const NOW: f64 = 1_800_000_000_000.0;

fn row(summary: &str, place: &str, shared_with: u32) -> serde_json::Value {
    serde_json::from_str(&page::row(
        "Box job",
        summary,
        (place, ""),
        shared_with,
        NOW,
        0,
    ))
    .unwrap()
}

/// `specs/yccg-cloud` ux-notes 20.12: what a browser holds of a workspace ends its tooltip and
/// name, worded by `curvyo-ui-core`.
#[test]
fn a_browser_row_says_in_tooltip_and_name_what_is_here() {
    let summary = r#"{"modified":1799999000000,"bytes":4200000,"documents":6}"#;
    let row = |here: &str| -> serde_json::Value {
        serde_json::from_str(&page::row("Box job", summary, ("cloud", here), 0, NOW, 0)).unwrap()
    };
    assert!(
        row("on-device")["tooltip"]
            .as_str()
            .unwrap()
            .ends_with("In the cloud · On this device")
    );
    assert!(
        row("on-device")["name"]
            .as_str()
            .unwrap()
            .ends_with("in the cloud, on this device")
    );
    assert!(
        row("kept")["tooltip"]
            .as_str()
            .unwrap()
            .ends_with(" · Kept on this device")
    );
    assert!(
        row("kept")["name"]
            .as_str()
            .unwrap()
            .ends_with(", kept on this device")
    );
    assert_eq!(row("")["name"], row("other")["name"]);
    assert!(!row("")["name"].as_str().unwrap().contains("this device"));
}

/// Criterion 45a and 45c: a row says only what the summary has, never zero.
#[test]
fn a_row_says_only_what_its_summary_has() {
    let full = row(
        r#"{"modified":1799999000000,"bytes":4200000,"documents":6}"#,
        "cloud",
        0,
    );
    assert_eq!(full["count"], "6");
    assert!(full["line"].as_str().unwrap().ends_with("4.2 MB"));
    assert!(full["tooltip"].as_str().unwrap().contains("6 documents"));
    assert!(full["tooltip"].as_str().unwrap().ends_with("In the cloud"));
    assert!(
        full["name"]
            .as_str()
            .unwrap()
            .starts_with("Box job, 6 documents, 4.2 MB, changed")
    );
    let counted = row(
        r#"{"modified":null,"bytes":null,"documents":3}"#,
        "cloud",
        0,
    );
    assert_eq!(counted["count"], "3");
    assert_eq!(
        counted["line"], "",
        "no time and no size: line 2 stays empty"
    );
    let none = row("", "cloud", 0);
    assert_eq!(none["count"], "");
    assert_eq!(none["line"], "");
    let shared = row(r#"{"documents":2}"#, "cloud", 2);
    assert!(
        shared["tooltip"]
            .as_str()
            .unwrap()
            .ends_with("Shared with 2 people")
    );
}

/// Criterion 45a, 18.3: a state replaces line 2 and is in the accessible name.
#[test]
fn a_state_replaces_line_two() {
    let device_only = row(r#"{"documents":1}"#, "device-only", 0);
    assert_eq!(device_only["line"], "On this device only");
    assert_eq!(device_only["name"], "Box job, on this device only");
    let receiving = row(r#"{"documents":1}"#, "Receiving 7 of 20", 0);
    assert_eq!(receiving["line"], "Receiving 7 of 20");
    assert_eq!(receiving["name"], "Box job, receiving 7 of 20");
}

#[test]
fn the_not_made_words_follow_the_reason_the_page_names() {
    assert_eq!(
        page::not_made("Box job", "no-answer"),
        "Box job was not made: the server did not answer in time."
    );
    assert_eq!(
        page::not_made("Box job", "cloud-full"),
        "Box job was not made: this cloud is full. Ask the cloud's operator."
    );
    assert_eq!(
        page::not_made("Box job", "storage-full"),
        "Box job was not made: this browser's storage is full."
    );
    assert_eq!(
        page::not_made("Box job", "anything else"),
        "Box job was not made: the server refused it."
    );
    assert_eq!(
        page::not_saved("Box job", ""),
        "Not saved to Box job: this browser's storage is full."
    );
    assert_eq!(
        page::not_saved("Box job", "Permission denied."),
        "Not saved to Box job: Permission denied."
    );
}

#[test]
fn every_word_the_page_asks_for_exists() {
    for key in [
        "new-workspace",
        "new-name-field",
        "create",
        "making",
        "deleting",
        "workspace-exists",
        "frozen-reason",
        "keys-reason",
        "not-now",
        "on-this-device-only",
        "not-on-this-computer",
        "save-to-cloud",
        "document-name-field",
        "workspace-pick",
        "save",
        "saving",
        "no-workspace-yet",
        "download-copy",
        "download-label",
    ] {
        assert!(!page::text(key).is_empty(), "{key}");
    }
    assert_eq!(page::text("no such key"), "");
}

#[test]
fn a_name_a_desktop_folder_cannot_take_is_refused_with_the_workspace_words() {
    assert_eq!(page::name_refusal("Box job"), "");
    assert_eq!(page::name_refusal("  "), "Enter a name.");
    assert_eq!(page::name_refusal("A/B"), "A name cannot contain / or \\.");
    assert_eq!(
        page::name_refusal("CON"),
        "This name is not allowed on this system."
    );
}

#[test]
fn a_new_workspace_is_named_in_the_free_name_rule() {
    assert_eq!(page::free_name("Untitled", "[]"), "Untitled");
    assert_eq!(
        page::free_name("Untitled", r#"["Untitled","untitled 2"]"#),
        "Untitled 3"
    );
    assert!(page::name_taken("box JOB", r#"["Box job"]"#));
    assert!(!page::name_taken("Lid", r#"["Box job"]"#));
    assert!(!page::name_taken("Lid", "not json"));
}

/// Criterion 66: a row's cloud is its workspace's own room's server, read from the marker's
/// `share.json`; anything else gives no cloud.
#[test]
fn a_held_workspace_names_its_own_cloud_from_its_marker() {
    let record = curvyo_document_core::WorkspaceRoomRecord {
        server: "wss://friend.example.org".to_owned(),
        workspace: [0x77; 16],
        server_seq: 4,
        synced_version: curvyo_document_core::DocumentVersion::never(),
    };
    let bytes = record.to_bytes().unwrap();
    assert_eq!(page::marker_server(&bytes), "wss://friend.example.org");
    assert_eq!(page::marker_server(b"{}"), "");
    assert_eq!(page::marker_server(b""), "");
}
