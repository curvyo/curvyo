//! The fixed texts of a room's server storage and of "Delete from server"
//! (`specs/yccg-cloud/ux-notes.md` 7.1 to 7.5): sizes, the usage description, the 90 and 100
//! percent lines, "the server cannot store", the delete confirm and its states. The frontend
//! only wires them.

/// The name of the outline button that starts the deletion.
pub const DELETE_BUTTON: &str = "Delete from server";
/// The confirm's destructive button.
pub const DELETE_CONFIRM: &str = "Delete";
/// The confirm's other button.
pub const DELETE_CANCEL: &str = "Cancel";
/// The status while the server is asked (`role="status"`, `aria-busy` on the block).
pub const DELETING: &str = "Deleting...";
/// The state word of a workspace the server deleted, until OK.
pub const DELETED_STATE: &str = "Deleted on the server";
/// The tooltip and description of the greyed button for a member who is no admin.
pub const ONLY_ADMIN: &str = "Only an admin can delete it from the server.";
/// The button that dismisses the deleted alert.
pub const OK: &str = "OK";
/// The alert of a room whose server cannot store (criterion 16), in My devices and in the open
/// workspace's block when it is that room.
pub const CANNOT_STORE_ALERT: &str = "The server cannot store changes. They are kept on this device. Ask the cloud's operator to check its disk.";

/// Decimal units, one decimal under 10: "850 MB", "1.2 GB", "12 GB", "2 GB".
#[must_use]
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut unit = 1;
    loop {
        // tenths of the unit, rounded; 999.5 and more is shown in the next unit
        let divisor = 1000_u128.pow(unit);
        let tenths = (u128::from(bytes) * 10 + divisor / 2) / divisor;
        if tenths >= 9_995 && (unit as usize) < UNITS.len() - 1 {
            unit += 1;
            continue;
        }
        return unit_text(tenths, UNITS[unit as usize]);
    }
}

fn unit_text(tenths: u128, unit: &str) -> String {
    if tenths < 100 {
        // under 10 units: one decimal, dropped when it is zero
        let whole = tenths / 10;
        let tenth = tenths % 10;
        if tenth == 0 {
            format!("{whole} {unit}")
        } else {
            format!("{whole}.{tenth} {unit}")
        }
    } else {
        format!("{} {unit}", (tenths + 5) / 10)
    }
}

/// "Server storage: 1.2 GB of 2 GB." for the state word's tooltip and the section's
/// description; empty for a room with no quota.
#[must_use]
pub fn usage_description(used: u64, quota: u64) -> String {
    if quota == 0 {
        return String::new();
    }
    format!(
        "Server storage: {} of {}.",
        size_text(used),
        size_text(quota)
    )
}

/// Whether the room's use is at 90 percent of its quota or more.
#[must_use]
pub fn almost_full(used: u64, quota: u64) -> bool {
    quota > 0 && u128::from(used) * 10 >= u128::from(quota) * 9
}

/// The status line from 90 percent: "Box job is almost full on the server: 1.8 GB of 2 GB."
#[must_use]
pub fn almost_full_line(name: &str, used: u64, quota: u64) -> String {
    format!(
        "{name} is almost full on the server: {} of {}.",
        size_text(used),
        size_text(quota)
    )
}

/// The alert of a refused write at 100 percent.
#[must_use]
pub fn full_alert(name: &str, quota: u64) -> String {
    format!(
        "{name} is full on the server ({}). New changes stay on this device until the cloud's operator raises the limit.",
        size_text(quota)
    )
}

pub(crate) fn changes_waiting(waiting: usize) -> String {
    format!(
        "{waiting} {} waiting",
        if waiting == 1 { "change" } else { "changes" }
    )
}

/// The sync state of a room that refuses writes as full: "Server full, 3 changes waiting", or
/// "Server full" when nothing waits (a new share's snapshot was refused).
#[must_use]
pub fn full_state(waiting: usize) -> String {
    match waiting {
        0 => "Server full".to_owned(),
        n => format!("Server full, {}", changes_waiting(n)),
    }
}

/// The sync state of a server that cannot store: "Server cannot store, 2 changes waiting", or
/// "Server cannot store" when nothing waits.
#[must_use]
pub fn cannot_store_state(waiting: usize) -> String {
    match waiting {
        0 => "Server cannot store".to_owned(),
        n => format!("Server cannot store, {}", changes_waiting(n)),
    }
}

/// The words who the deletion reaches, after "deleted for": "your 3 devices and for Ben".
fn reach(own_devices: usize, others: &[&str]) -> String {
    let mut parts = Vec::new();
    match own_devices {
        0 => {}
        1 => parts.push("you".to_owned()),
        n => parts.push(format!("your {n} devices")),
    }
    match others {
        [] => {}
        [one] => parts.push((*one).to_owned()),
        [one, two] => parts.push(format!("{one} and {two}")),
        [one, two, rest @ ..] => parts.push(format!(
            "{one}, {two} and {} other {}",
            rest.len(),
            if rest.len() == 1 { "person" } else { "people" }
        )),
    }
    parts.join(" and for ")
}

/// The confirm's sentence: names what is deleted and what stays. `others` are the other makers
/// of the room by name, at most two are named, the rest counted.
#[must_use]
pub fn delete_confirm(name: &str, own_devices: usize, others: &[&str]) -> String {
    let who = reach(own_devices, others);
    let deleted = if who.is_empty() {
        "Its data there is deleted.".to_owned()
    } else {
        format!("Its data there is deleted for {who}.")
    };
    format!("Delete {name} from the server? {deleted} Every device keeps its copy as local files.")
}

/// The sentence of [`deleted_alert`] that is true of a desktop only: a browser keeps no files
/// the person can reach (UX review b4b N1, `ux-notes.md` 17.9 M4).
const KEEPS_FILES: &str = " Your copy stays here as local files.";

/// The alert of a device that learns of the deletion (UX notes 7.5), as a desktop reads it.
#[must_use]
pub fn deleted_alert(name: &str) -> String {
    format!("{name} was deleted on the server.{KEEPS_FILES}")
}

/// The alert of a device that learns of the deletion on `desktop` or in a browser, which keeps
/// no files and says only the first sentence.
#[must_use]
pub fn deleted_alert_for(name: &str, desktop: bool) -> String {
    if desktop {
        deleted_alert(name)
    } else {
        format!("{name} was deleted on the server.")
    }
}

/// `text` as the host reads it: a browser's form of a [`deleted_alert`] drops the sentence about
/// local files, every other text is unchanged.
#[must_use]
pub fn for_host(text: &str, desktop: bool) -> String {
    match text.strip_suffix(KEEPS_FILES) {
        Some(first) if !desktop => first.to_owned(),
        _ => text.to_owned(),
    }
}

/// The failure when the server did not answer in 30 s.
#[must_use]
pub fn delete_timeout(name: &str) -> String {
    format!("Could not delete {name} from the server: the server did not answer in time.")
}

/// The failure when the server could not store the deletion (**Proposal**, the shape of the
/// time-out text).
#[must_use]
pub fn delete_not_stored(name: &str) -> String {
    format!(
        "Could not delete {name} from the server: the server cannot store the deletion. Nothing was deleted."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_decimal_with_one_decimal_under_ten() {
        assert_eq!(size_text(0), "0 B");
        assert_eq!(size_text(999), "999 B");
        assert_eq!(size_text(1_000), "1 kB");
        assert_eq!(size_text(1_500), "1.5 kB");
        assert_eq!(size_text(850_000_000), "850 MB");
        assert_eq!(size_text(1_200_000_000), "1.2 GB");
        assert_eq!(size_text(2_000_000_000), "2 GB");
        assert_eq!(size_text(12_000_000_000), "12 GB");
        assert_eq!(size_text(9_960_000_000), "10 GB");
        assert_eq!(size_text(999_600_000), "1 GB");
        assert_eq!(size_text(412_345_678), "412 MB");
        assert_eq!(size_text(u64::MAX), "18446744 TB");
    }

    #[test]
    fn the_usage_is_the_tooltip_words() {
        assert_eq!(
            usage_description(1_200_000_000, 2_000_000_000),
            "Server storage: 1.2 GB of 2 GB."
        );
        assert_eq!(usage_description(5, 0), "");
    }

    #[test]
    fn ninety_percent_starts_the_line() {
        assert!(!almost_full(1_799_999_999, 2_000_000_000));
        assert!(almost_full(1_800_000_000, 2_000_000_000));
        assert!(!almost_full(10, 0));
        assert_eq!(
            almost_full_line("Box job", 1_800_000_000, 2_000_000_000),
            "Box job is almost full on the server: 1.8 GB of 2 GB."
        );
    }

    #[test]
    fn the_full_and_cannot_store_texts_are_the_ux_notes_words() {
        assert_eq!(
            full_alert("Box job", 2_000_000_000),
            "Box job is full on the server (2 GB). New changes stay on this device until the cloud's operator raises the limit."
        );
        assert_eq!(full_state(3), "Server full, 3 changes waiting");
        assert_eq!(full_state(1), "Server full, 1 change waiting");
        assert_eq!(full_state(0), "Server full");
        assert_eq!(cannot_store_state(0), "Server cannot store");
        assert_eq!(
            cannot_store_state(2),
            "Server cannot store, 2 changes waiting"
        );
        assert_eq!(
            CANNOT_STORE_ALERT,
            "The server cannot store changes. They are kept on this device. Ask the cloud's operator to check its disk."
        );
    }

    #[test]
    fn the_confirm_names_what_is_deleted_and_what_stays() {
        assert_eq!(
            delete_confirm("Box job", 3, &["Ben"]),
            "Delete Box job from the server? Its data there is deleted for your 3 devices and for Ben. Every device keeps its copy as local files."
        );
        assert_eq!(
            delete_confirm("Box job", 3, &[]),
            "Delete Box job from the server? Its data there is deleted for your 3 devices. Every device keeps its copy as local files."
        );
        assert_eq!(
            delete_confirm("Box job", 1, &["Ben", "Cora"]),
            "Delete Box job from the server? Its data there is deleted for you and for Ben and Cora. Every device keeps its copy as local files."
        );
        assert_eq!(
            delete_confirm("Box job", 2, &["Ben", "Cora", "Dan", "Eve"]),
            "Delete Box job from the server? Its data there is deleted for your 2 devices and for Ben, Cora and 2 other people. Every device keeps its copy as local files."
        );
        assert_eq!(
            delete_confirm("Box job", 2, &["Ben", "Cora", "Dan"]),
            "Delete Box job from the server? Its data there is deleted for your 2 devices and for Ben, Cora and 1 other person. Every device keeps its copy as local files."
        );
        assert_eq!(
            delete_confirm("Box job", 0, &[]),
            "Delete Box job from the server? Its data there is deleted. Every device keeps its copy as local files."
        );
    }

    #[test]
    fn the_states_are_the_ux_notes_words() {
        assert_eq!(DELETE_BUTTON, "Delete from server");
        assert_eq!(DELETING, "Deleting...");
        assert_eq!(DELETED_STATE, "Deleted on the server");
        assert_eq!(ONLY_ADMIN, "Only an admin can delete it from the server.");
        assert_eq!(
            deleted_alert("Box job"),
            "Box job was deleted on the server. Your copy stays here as local files."
        );
        assert_eq!(deleted_alert_for("Box job", true), deleted_alert("Box job"));
        assert_eq!(
            deleted_alert_for("Box job", false),
            "Box job was deleted on the server."
        );
        let desktop_text = deleted_alert("Box job");
        assert_eq!(for_host(&desktop_text, true), desktop_text);
        assert_eq!(
            for_host(&desktop_text, false),
            "Box job was deleted on the server."
        );
        assert_eq!(for_host("Other text.", false), "Other text.");
        assert_eq!(
            delete_timeout("Box job"),
            "Could not delete Box job from the server: the server did not answer in time."
        );
        assert!(delete_not_stored("Box job").ends_with("Nothing was deleted."));
    }
}
