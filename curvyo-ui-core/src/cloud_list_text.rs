//! The words of the File tab's cloud sections (`specs/yccg-cloud/ux-notes.md` 18.9, PR c1): the
//! section, New workspace and its keys step, the workspace rows, Save to cloud and Download a
//! copy. Names, sizes, times and clouds are passed in; the frontend only wires them.

use curvyo_document_core::{UnixMillis, WorkspaceSummary};

use crate::cloud_storage_text::size_text;
use crate::workspace_text::{change_time_text, document_count_text};

/// The heading's icon button and the form's group name.
pub const NEW_WORKSPACE: &str = "New workspace";
/// The label of the form's name field.
pub const NEW_NAME_FIELD: &str = "Name of the new workspace";
/// The form's apply button; pressed again after "not made" it is the retry.
pub const CREATE: &str = "Create";
/// The hidden status while the workspace is made, read once.
pub const MAKING: &str = "Making workspace...";
/// The field refusal for a name this cloud's workspaces already have.
pub const WORKSPACE_EXISTS: &str = "A workspace with this name exists.";
/// New workspace greyed in a frozen group (ux-notes 18.10 answer A5, **Proposal**): the first
/// sentence of `recovery_code_text::FROZEN_REASON`.
pub const FROZEN_REASON: &str = "Your devices removed each other earlier.";

/// The reason of a greyed New workspace on a cloud that requires a newer app (18.4).
pub const NEEDS_NEWER_REASON: &str = "This cloud requires a newer Curvyo.";

/// The keys step's reason (Frage dfq7 B): the tooltip and accessible description of its Make a
/// recovery code; the step itself shows no line (ux-notes 18.5).
pub const KEYS_REASON: &str = "Only this browser holds the keys to your documents.";
/// The keys step's other button.
pub const NOT_NOW: &str = "Not now";

/// The row state of a browser workspace whose share ended.
pub const ON_THIS_DEVICE_ONLY: &str = "On this device only";
/// The row state of a switched-on workspace this desktop does not hold yet.
pub const NOT_ON_THIS_COMPUTER: &str = "Not on this computer";
/// The caption over the workspace list while the section shows Recent (`ux-notes.md` 21.1).
pub const WORKSPACES_CAPTION: &str = "Workspaces";

/// The section's button that copies the open project into a cloud workspace.
pub const SAVE_TO_CLOUD: &str = "Save to cloud...";
/// The label of Save to cloud's name field.
pub const DOCUMENT_NAME_FIELD: &str = "Document name";
/// The label of Save to cloud's workspace list.
pub const WORKSPACE_PICK: &str = "Workspace";
/// Save to cloud's apply button.
pub const SAVE: &str = "Save";
/// The status while Save to cloud writes, read once.
pub const SAVING: &str = "Saving...";
/// Save to cloud greyed in a browser that holds no workspace of this cloud.
pub const NO_WORKSPACE_YET: &str = "Make a workspace with New workspace first.";

/// The browser's button beside Save while a cloud document is open: its tooltip and accessible name.
pub const DOWNLOAD_COPY: &str = "Download a copy";
/// Its visible label, the start of [`DOWNLOAD_COPY`] (label in name), short enough for Save's width.
pub const DOWNLOAD_LABEL: &str = "Download";

/// The first name New workspace offers, and the name of a project no file holds that Save
/// stores into the open workspace (ux-notes 18.4, 18.6).
pub const UNTITLED: &str = "Untitled";

/// The cloud section's state line while the device group room is not connected (0096 5.1's word).
pub const OFFLINE_WORD: &str = "Offline";

/// Why New workspace made nothing (ux-notes 18.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotMade {
    /// No answer in 30 s, or the connection dropped.
    NoAnswer,
    /// The cloud refused the room's first snapshot as full (account or total quota).
    CloudFull,
    /// `login-required` arrived meanwhile.
    LoginRequired,
    /// `account-disabled` arrived meanwhile.
    AccountDisabled,
    /// This browser's storage refused the write.
    StorageFull,
    /// Any other refusal.
    Refused,
}

/// Why Save to cloud wrote nothing (ux-notes 18.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSaved<'a> {
    /// This browser's storage refused the write.
    StorageFull,
    /// The desktop's write failed with the system's reason.
    System(&'a str),
    /// Another workspace was opening: nothing was stored (c1 fix round 4, `lib/workspaceSwitch.ts`).
    Switching,
    /// The workspace's list is held by no session here (not open, no runner, no marker).
    Unavailable,
}

/// Where a workspace row's workspace is (criterion 45a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPlace<'a> {
    /// In the cloud, shared with `shared_with` other people (0 for none).
    InTheCloud {
        /// How many other people take part.
        shared_with: usize,
    },
    /// A browser workspace whose share ended.
    OnThisDeviceOnly,
    /// A state word that replaces line 2: "Receiving 7 of 20", "Not on this computer", "Server
    /// full, 3 changes waiting".
    State(&'a str),
}

/// The section's accessible name and the list's name: "Workspaces on cloud.lan" (`cloud` in its
/// shown form, `share_text::server_shown`).
#[must_use]
pub fn section_name(cloud: &str) -> String {
    format!("Workspaces on {cloud}")
}

/// The alert under New workspace's buttons: "Box job was not made: the server did not answer in
/// time."
#[must_use]
pub fn not_made(name: &str, reason: NotMade) -> String {
    let why = match reason {
        NotMade::NoAnswer => "the server did not answer in time.",
        NotMade::CloudFull => "this cloud is full. Ask the cloud's operator.",
        NotMade::LoginRequired => "this cloud requires a login. Sign in, then try again.",
        NotMade::AccountDisabled => "the account your devices belong to is disabled.",
        NotMade::StorageFull => "this browser's storage is full.",
        NotMade::Refused => "the server refused it.",
    };
    format!("{name} was not made: {why}")
}

/// The alert after Cancel when the server did not confirm the deletion of the room the attempt
/// made (architect review R1, **Proposal**): "Box job is not deleted from the server yet. This
/// browser deletes it the next time it starts."
#[must_use]
pub fn not_deleted_yet(name: &str) -> String {
    format!(
        "{name} is not deleted from the server yet. This browser deletes it the next time it starts."
    )
}

/// The alert of a write refused by the account's or the instance's quota rather than the room's
/// (ux-notes 18.10 answer A3, **Proposal**; `curvyo_sync_core::FullCause::Cloud`): "This cloud is
/// full. New changes to Box job stay on this device until the cloud's operator raises the
/// limit."
#[must_use]
pub fn cloud_full_alert(name: &str) -> String {
    format!(
        "This cloud is full. New changes to {name} stay on this device until the cloud's operator raises the limit."
    )
}

/// A row's line 2: "12:03 · 4.2 MB", only the values the summary has ("4.2 MB" alone, or empty;
/// criterion 45c). Times in local time `offset_minutes` east of UTC.
#[must_use]
pub fn row_line(summary: &WorkspaceSummary, now: UnixMillis, offset_minutes: i32) -> String {
    let mut parts = Vec::new();
    if let Some(modified) = summary.modified {
        parts.push(time(modified, now, offset_minutes));
    }
    if let Some(bytes) = summary.bytes {
        parts.push(size_text(bytes.0));
    }
    parts.join(" · ")
}

/// The bare count at line 1's right: "6".
#[must_use]
pub fn documents_count(documents: u32) -> String {
    documents.to_string()
}

/// A row's tooltip: "6 documents · 4.2 MB · Changed 2 Nov 12:03 · In the cloud · Shared with 2
/// people"; values the summary lacks are left out.
#[must_use]
pub fn row_tooltip(
    summary: &WorkspaceSummary,
    now: UnixMillis,
    offset_minutes: i32,
    place: RowPlace<'_>,
) -> String {
    let mut parts = summary_parts(summary, now, offset_minutes, "Changed");
    match place {
        RowPlace::InTheCloud { shared_with } => {
            parts.push("In the cloud".to_owned());
            if shared_with > 0 {
                parts.push(format!("Shared with {}", people(shared_with)));
            }
        }
        RowPlace::OnThisDeviceOnly => parts.push(ON_THIS_DEVICE_ONLY.to_owned()),
        RowPlace::State(state) => parts.push(state.to_owned()),
    }
    parts.join(" · ")
}

/// A row's accessible name: "Box job, 6 documents, 4.2 MB, changed 2 Nov 12:03, in the cloud",
/// "..., shared with 2 people", "Poster, on this device only", "Lid kit, receiving 7 of 20".
#[must_use]
pub fn row_name(
    name: &str,
    summary: &WorkspaceSummary,
    now: UnixMillis,
    offset_minutes: i32,
    place: RowPlace<'_>,
) -> String {
    let mut parts = vec![name.to_owned()];
    match place {
        RowPlace::InTheCloud { shared_with } => {
            parts.extend(summary_parts(summary, now, offset_minutes, "changed"));
            parts.push("in the cloud".to_owned());
            if shared_with > 0 {
                parts.push(format!("shared with {}", people(shared_with)));
            }
        }
        RowPlace::OnThisDeviceOnly => parts.push(lower_first(ON_THIS_DEVICE_ONLY)),
        RowPlace::State(state) => parts.push(lower_first(state)),
    }
    parts.join(", ")
}

/// What a browser holds of a cloud workspace (`specs/yccg-cloud` criteria 52 c, 53 a; ux-notes
/// 20.3, 20.4): said only in the row's tooltip and name, never on its surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowHere {
    /// Not every document is here (or a desktop): nothing is said.
    Nothing,
    /// Every document of it is on this device.
    OnDevice,
    /// It is kept on this device.
    Kept,
}

/// [`row_tooltip`] with what this browser holds of the workspace: "... · In the cloud · On this
/// device", "... · Kept on this device" (ux-notes 20.12).
#[must_use]
pub fn row_tooltip_here(
    summary: &WorkspaceSummary,
    now: UnixMillis,
    offset_minutes: i32,
    place: RowPlace<'_>,
    here: RowHere,
) -> String {
    let tooltip = row_tooltip(summary, now, offset_minutes, place);
    match here {
        RowHere::Nothing => tooltip,
        RowHere::OnDevice => tooltip + crate::cloud_open_text::ON_DEVICE_TOOLTIP,
        RowHere::Kept => tooltip + crate::cloud_open_text::KEPT_TOOLTIP,
    }
}

/// [`row_name`] with what this browser holds of the workspace: "..., on this device", "...,
/// kept on this device" (ux-notes 20.12).
#[must_use]
pub fn row_name_here(
    name: &str,
    summary: &WorkspaceSummary,
    now: UnixMillis,
    offset_minutes: i32,
    place: RowPlace<'_>,
    here: RowHere,
) -> String {
    let label = row_name(name, summary, now, offset_minutes, place);
    match here {
        RowHere::Nothing => label,
        RowHere::OnDevice => label + crate::cloud_open_text::ON_DEVICE_NAME,
        RowHere::Kept => label + crate::cloud_open_text::KEPT_NAME,
    }
}

/// Save to cloud's form name: "Save Poster to cloud.lan".
#[must_use]
pub fn save_to_cloud_name(project: &str, cloud: &str) -> String {
    format!("Save {project} to {cloud}")
}

/// Save to cloud's field refusal: "A document with this name exists in Box job."
#[must_use]
pub fn document_exists(workspace: &str) -> String {
    format!("A document with this name exists in {workspace}.")
}

/// Save to cloud's alert: "Not saved to Box job: this browser's storage is full."
#[must_use]
pub fn not_saved_to(workspace: &str, reason: NotSaved<'_>) -> String {
    match reason {
        NotSaved::StorageFull => {
            format!("Not saved to {workspace}: this browser's storage is full.")
        }
        NotSaved::System(why) => {
            let why = why.trim_end_matches('.');
            format!("Not saved to {workspace}: {why}.")
        }
        NotSaved::Switching => format!("Not saved to {workspace}: another workspace is opening."),
        NotSaved::Unavailable => {
            format!("Not saved to {workspace}: the workspace is not available here.")
        }
    }
}

fn summary_parts(
    summary: &WorkspaceSummary,
    now: UnixMillis,
    offset_minutes: i32,
    changed: &str,
) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(documents) = summary.documents {
        parts.push(document_count_text(documents as usize));
    }
    if let Some(bytes) = summary.bytes {
        parts.push(size_text(bytes.0));
    }
    if let Some(modified) = summary.modified {
        parts.push(format!("{changed} {}", time(modified, now, offset_minutes)));
    }
    parts
}

fn time(at: UnixMillis, now: UnixMillis, offset_minutes: i32) -> String {
    let seconds = |ms: UnixMillis| u64::try_from(ms.get().div_euclid(1000)).unwrap_or(0);
    change_time_text(seconds(at), seconds(now), offset_minutes)
}

fn people(count: usize) -> String {
    if count == 1 {
        "1 person".to_owned()
    } else {
        format!("{count} people")
    }
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::ByteCount;

    use super::*;

    /// 2025-11-02 12:03 UTC and the same day at 18:00.
    const SAVED: i64 = 1_762_084_980_000;
    const TODAY: i64 = 1_762_106_400_000;
    /// 2025-11-05.
    const LATER: i64 = 1_762_351_200_000;

    fn full() -> WorkspaceSummary {
        WorkspaceSummary {
            modified: Some(UnixMillis::new(SAVED)),
            bytes: Some(ByteCount(4_200_000)),
            documents: Some(6),
        }
    }

    #[test]
    fn the_fixed_words_are_those_of_the_ux_notes() {
        assert_eq!(section_name("cloud.lan"), "Workspaces on cloud.lan");
        assert_eq!(NEW_WORKSPACE, "New workspace");
        assert_eq!(NEW_NAME_FIELD, "Name of the new workspace");
        assert_eq!(CREATE, "Create");
        assert_eq!(MAKING, "Making workspace...");
        assert_eq!(WORKSPACE_EXISTS, "A workspace with this name exists.");
        assert_eq!(
            KEYS_REASON,
            "Only this browser holds the keys to your documents."
        );
        assert_eq!(NOT_NOW, "Not now");
        assert_eq!(ON_THIS_DEVICE_ONLY, "On this device only");
        assert_eq!(NOT_ON_THIS_COMPUTER, "Not on this computer");
        assert_eq!(SAVE_TO_CLOUD, "Save to cloud...");
        assert_eq!(DOCUMENT_NAME_FIELD, "Document name");
        assert_eq!(WORKSPACE_PICK, "Workspace");
        assert_eq!(SAVE, "Save");
        assert_eq!(SAVING, "Saving...");
        assert_eq!(
            NO_WORKSPACE_YET,
            "Make a workspace with New workspace first."
        );
        assert_eq!(DOWNLOAD_COPY, "Download a copy");
        assert_eq!(DOWNLOAD_LABEL, "Download");
        assert_eq!(UNTITLED, "Untitled");
        assert!(DOWNLOAD_COPY.starts_with(DOWNLOAD_LABEL), "label in name");
        assert_eq!(
            save_to_cloud_name("Poster", "cloud.lan"),
            "Save Poster to cloud.lan"
        );
        assert_eq!(
            document_exists("Box job"),
            "A document with this name exists in Box job."
        );
    }

    #[test]
    fn the_frozen_reason_is_the_first_sentence_of_the_recovery_codes() {
        assert!(crate::recovery_code_text::FROZEN_REASON.starts_with(FROZEN_REASON));
    }

    #[test]
    fn not_made_names_each_cause() {
        let cases = [
            (
                NotMade::NoAnswer,
                "Box job was not made: the server did not answer in time.",
            ),
            (
                NotMade::CloudFull,
                "Box job was not made: this cloud is full. Ask the cloud's operator.",
            ),
            (
                NotMade::LoginRequired,
                "Box job was not made: this cloud requires a login. Sign in, then try again.",
            ),
            (
                NotMade::AccountDisabled,
                "Box job was not made: the account your devices belong to is disabled.",
            ),
            (
                NotMade::StorageFull,
                "Box job was not made: this browser's storage is full.",
            ),
            (
                NotMade::Refused,
                "Box job was not made: the server refused it.",
            ),
        ];
        for (reason, text) in cases {
            assert_eq!(not_made("Box job", reason), text);
        }
    }

    #[test]
    fn a_cancel_the_server_did_not_confirm_says_when_it_is_deleted() {
        assert_eq!(
            not_deleted_yet("Box job"),
            "Box job is not deleted from the server yet. This browser deletes it the next time it starts."
        );
    }

    #[test]
    fn not_saved_names_the_workspace() {
        assert_eq!(
            not_saved_to("Box job", NotSaved::StorageFull),
            "Not saved to Box job: this browser's storage is full."
        );
        assert_eq!(
            not_saved_to("Box job", NotSaved::System("Permission denied.")),
            "Not saved to Box job: Permission denied."
        );
        assert_eq!(
            not_saved_to("Box job", NotSaved::Switching),
            "Not saved to Box job: another workspace is opening."
        );
        assert_eq!(
            not_saved_to("Box job", NotSaved::Unavailable),
            "Not saved to Box job: the workspace is not available here."
        );
    }

    #[test]
    fn the_cloud_full_alert_names_the_workspace() {
        assert_eq!(
            cloud_full_alert("Box job"),
            "This cloud is full. New changes to Box job stay on this device until the cloud's operator raises the limit."
        );
    }

    #[test]
    fn line_two_shows_what_the_summary_has() {
        let now = UnixMillis::new(TODAY);
        assert_eq!(row_line(&full(), now, 0), "12:03 · 4.2 MB");
        assert_eq!(
            row_line(&full(), UnixMillis::new(LATER), 0),
            "2 Nov 12:03 · 4.2 MB"
        );
        let size_only = WorkspaceSummary {
            modified: None,
            ..full()
        };
        assert_eq!(row_line(&size_only, now, 0), "4.2 MB");
        let count_only = WorkspaceSummary {
            documents: Some(2),
            ..WorkspaceSummary::default()
        };
        assert_eq!(
            row_line(&count_only, now, 0),
            "",
            "no value it does not have"
        );
        assert_eq!(documents_count(6), "6");
    }

    #[test]
    fn the_tooltip_and_the_name_say_where_it_is() {
        let now = UnixMillis::new(LATER);
        let cloud = RowPlace::InTheCloud { shared_with: 0 };
        assert_eq!(
            row_tooltip(&full(), now, 0, cloud),
            "6 documents · 4.2 MB · Changed 2 Nov 12:03 · In the cloud"
        );
        assert_eq!(
            row_tooltip(&full(), now, 0, RowPlace::InTheCloud { shared_with: 2 }),
            "6 documents · 4.2 MB · Changed 2 Nov 12:03 · In the cloud · Shared with 2 people"
        );
        assert_eq!(
            row_name("Box job", &full(), now, 0, cloud),
            "Box job, 6 documents, 4.2 MB, changed 2 Nov 12:03, in the cloud"
        );
        assert_eq!(
            row_name(
                "Box job",
                &full(),
                now,
                0,
                RowPlace::InTheCloud { shared_with: 1 }
            ),
            "Box job, 6 documents, 4.2 MB, changed 2 Nov 12:03, in the cloud, shared with 1 person"
        );
        assert_eq!(
            row_name("Poster", &full(), now, 0, RowPlace::OnThisDeviceOnly),
            "Poster, on this device only"
        );
        assert_eq!(
            row_name(
                "Lid kit",
                &full(),
                now,
                0,
                RowPlace::State("Receiving 7 of 20")
            ),
            "Lid kit, receiving 7 of 20"
        );
        let unsaved = WorkspaceSummary::default();
        assert_eq!(
            row_name("Old", &unsaved, now, 0, cloud),
            "Old, in the cloud",
            "a workspace with no summary yet"
        );
    }
}
