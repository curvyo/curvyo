//! The Settings tab as the panel draws it: groups of rows, the bar's enabling and the footer.

use std::collections::BTreeSet;

use curvyo_connector_core::{CATALOGUE, Editor, Group, SettingKey, entry_of, same};
use serde::Serialize;

use super::enabling::{Link, read_cause, write_cause};
use super::locks;
use super::{Busy, SettingsModel};

/// One row of the table.
#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)] // the row's independent flags, sent as they are
pub struct RowView {
    /// `$110`.
    pub key: String,
    /// The name in words; "Unknown" for a number the catalogue has no name for.
    pub name: String,
    /// `number`, `switch`, `mask`, `raw` or `text` (a value that is no number, shown only).
    pub kind: &'static str,
    /// The value shown (the edit, else the read); empty when the controller did not answer.
    pub value: String,
    /// The unit after the number.
    pub unit: &'static str,
    /// The value that was read, when the row is changed and the controller listed it.
    pub was: Option<String>,
    /// The value differs from the read.
    pub changed: bool,
    /// The controller refused this row's write.
    pub invalid: bool,
    /// The controller did not answer this number: the row is empty and unknown.
    pub unknown: bool,
    /// The viewer may edit it.
    pub editable: bool,
    /// How many axis cells a mask shows.
    pub axes: u8,
    /// The connector holds a lock on it: plain text, and the glyph.
    pub locked: bool,
    /// The glyph's accessible name and tooltip, when locked.
    pub lock: Option<String>,
    /// "not written" (a pending change on a locked row) or "locked, not changed".
    pub note: Option<&'static str>,
    /// The key as its file writes it, the secondary text of a file source's row (`M92 X`,
    /// `[AXIS_X] MAX_VELOCITY`); left out for GRBL, whose secondary text is the `$n`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The line of detail under the row (a Duet parameter another file sets again).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// One group of rows.
#[derive(Debug, Serialize)]
pub struct GroupView {
    /// The heading.
    pub name: &'static str,
    /// The rows.
    pub rows: Vec<RowView>,
    /// How many of them are changed.
    pub changed: usize,
    /// How many of them are locked.
    pub locked: usize,
}

/// A button of the bar.
#[derive(Debug, Serialize)]
pub struct Control {
    /// It can be pressed.
    pub enabled: bool,
    /// Why not, in words.
    pub cause: Option<String>,
    /// It waits for its answer.
    pub busy: bool,
}

/// The bar; `write` and `load` are absent for a member.
#[derive(Debug, Serialize)]
pub struct Bar {
    /// Read.
    pub read: Control,
    /// Write, `count` rows.
    pub write: Option<Control>,
    /// How many rows Write would send.
    pub write_count: usize,
    /// Load is in the tree.
    pub load: bool,
    /// Save.
    pub save: Control,
}

/// The footer.
#[derive(Debug, Serialize)]
pub struct Footer {
    /// When the table was read, Unix milliseconds.
    pub read_at_ms: Option<i64>,
    /// How many settings the controller answered.
    pub answered: usize,
    /// How many rows are changed.
    pub changed: usize,
    /// How many settings are locked at the connector.
    pub locked: usize,
}

/// The whole tab.
#[derive(Debug, Serialize)]
pub struct PaneView {
    /// Nothing was read yet in this session.
    pub not_read: bool,
    /// The viewer is a member: every value is plain text.
    pub member: bool,
    /// The groups, in the order they are drawn; none while nothing was read.
    pub groups: Vec<GroupView>,
    /// The bar.
    pub bar: Bar,
    /// The footer.
    pub footer: Footer,
    /// The failure line, `None` when there is none.
    pub failure: Option<String>,
    /// The lock line under the bar: an owner's, when something is locked (UX 3.1).
    pub lock_line: Option<String>,
    /// The Program group (slice 3, UX 4): profile data of a laser or CNC machine, shown whether
    /// or not the table was read; `None` for a machine of another family.
    pub program: Option<crate::session::machines::program::ProgramView>,
    /// Where the table is from: `grbl` or `linuxcnc_ini`.
    pub source: curvyo_connector_core::SettingsSource,
    /// A quiet line of cause: a file source without rows (UX 19.5).
    pub info: Option<String>,
    /// The diff in place of the table, when it is open (UX 19.4).
    pub review: Option<super::file_source::ReviewView>,
    /// The state line "Takes effect after `LinuxCNC` restarts" (or a reset, a restart), once a
    /// row was written.
    pub restart_line: Option<&'static str>,
}

/// The highest axis count a read shows: X, Y, Z, and A, B, C where grblHAL answered them.
pub(super) fn axes_of(model: &SettingsModel) -> u8 {
    let Some(read) = &model.read else { return 3 };
    let has = |base: u16| {
        (0..6)
            .rev()
            .find(|i| read.table.get(&SettingKey::of(base + i)).is_some())
    };
    let top = [100_u16, 110, 120, 130].into_iter().filter_map(has).max();
    top.map_or(3, |i| u8::try_from(i + 1).unwrap_or(6).max(3))
}

pub(super) fn row_of(model: &SettingsModel, key: &SettingKey, owner: bool, axes: u8) -> RowView {
    let entry = entry_of(key);
    let read = model.read.as_ref().and_then(|r| r.table.get(key));
    let edit = model.edits.get(key);
    let lock = model.locks.get(key);
    let shown = model.shown(key);
    let edited = edit.is_some_and(|e| read.is_none_or(|r| !same(r, e)));
    // A row a test run kept differs from the value before the run (S4b-C7).
    let drift = model
        .baseline
        .get(key)
        .filter(|b| edit.is_none() && read.is_some_and(|r| !same(r, b)));
    let changed = edited || drift.is_some();
    let numeric = shown.is_none_or(|s| s.number().is_some());
    let kind = match (entry.map(|e| e.editor), numeric) {
        (_, false) => "text",
        (Some(Editor::Switch), _) => "switch",
        (Some(Editor::Mask), _) => "mask",
        (Some(Editor::Number { .. }), _) => "number",
        (None, _) => "raw",
    };
    let writable = entry.is_none_or(|e| e.writable);
    RowView {
        key: key.to_string(),
        name: entry.map_or("Unknown", |e| e.name).to_owned(),
        kind,
        value: shown.map(ToString::to_string).unwrap_or_default(),
        unit: entry.map_or("", |e| e.unit.label()),
        was: if changed && lock.is_none() {
            drift.or(read).map(ToString::to_string)
        } else {
            None
        },
        changed,
        invalid: model.refused.as_ref() == Some(key),
        unknown: shown.is_none(),
        editable: owner && writable && numeric && shown.is_some() && lock.is_none(),
        axes,
        locked: lock.is_some(),
        lock: lock.map(locks::glyph_words),
        note: match lock {
            Some(_) if changed => Some("not written"),
            Some(_) if model.not_changed.contains(key) => Some("locked, not changed"),
            _ => None,
        },
        code: None,
        detail: None,
    }
}

/// The groups of the catalogue's numbers the controller answered (or the maker added), in the
/// order they are drawn, then the numbers the catalogue has no name for.
fn groups_of(model: &SettingsModel, owner: bool, axes: u8) -> Vec<GroupView> {
    let mut groups: Vec<GroupView> = Vec::new();
    let mut push = |name: &'static str, rows: Vec<RowView>| {
        if !rows.is_empty() {
            let changed = rows.iter().filter(|r| r.changed).count();
            let locked = rows.iter().filter(|r| r.locked).count();
            groups.push(GroupView {
                name,
                rows,
                changed,
                locked,
            });
        }
    };
    for group in [
        Group::Motion,
        Group::LimitsAndHoming,
        Group::Travel,
        Group::SpindleAndLaser,
        Group::MotorsAndSteps,
        Group::DirectionsAndInputs,
        Group::StatusReport,
    ] {
        let rows = CATALOGUE
            .iter()
            .filter(|e| e.group == group)
            .filter(|e| e.always || model.shown(&e.key()).is_some())
            .map(|e| row_of(model, &e.key(), owner, axes))
            .collect();
        push(group.name(), rows);
    }
    let mut others: BTreeSet<SettingKey> = BTreeSet::new();
    if let Some(read) = &model.read {
        others.extend(read.table.iter().map(|(k, _)| k.clone()));
    }
    others.extend(model.edits.keys().cloned());
    let rows = others
        .iter()
        .filter(|k| entry_of(k).is_none())
        .map(|k| row_of(model, k, owner, axes))
        .collect();
    push(Group::Other.name(), rows);
    groups
}

/// Builds the tab of `model` for a viewer on `link`.
pub(super) fn build(model: &SettingsModel, link: &Link) -> PaneView {
    let read = model.read.as_ref();
    // Nothing is shown, and nothing can be written, before a read: the rows to write are the
    // edits against what was read (`base`).
    let groups = if read.is_some() && model.is_file() {
        model.file_groups(link.owner)
    } else if read.is_some() {
        groups_of(model, link.owner, axes_of(model))
    } else {
        Vec::new()
    };
    let changed: usize = groups.iter().map(|g| g.changed).sum();
    let write_count = read.map_or(0, |r| {
        curvyo_connector_core::write_rows(&r.table, &model.open_edits())
            .rows
            .len()
    });
    PaneView {
        not_read: read.is_none(),
        member: !link.owner,
        bar: bar(model, link, write_count),
        footer: Footer {
            read_at_ms: read.map(|r| r.at_ms),
            answered: read.map_or(0, |r| r.table.len()),
            changed: if read.is_some() {
                changed
            } else {
                model.edits.len()
            },
            locked: model.locks.len(),
        },
        groups,
        failure: model.failure.clone(),
        lock_line: link
            .owner
            .then(|| {
                locks::state_line(
                    &model.locks,
                    model.everything_locked(),
                    (link.connector.as_deref(), link.machine.as_deref()),
                )
            })
            .flatten(),
        program: None,
        source: model.source,
        info: model
            .cause
            .clone()
            .filter(|c| c == model.source.unreachable_words()),
        review: model.review_view(link),
        restart_line: (model.is_file() && !model.restart.is_empty())
            .then(|| model.source.takes_effect_line())
            .flatten(),
    }
}

fn bar(model: &SettingsModel, link: &Link, write_count: usize) -> Bar {
    let busy = model.busy;
    let read_cause =
        read_cause(link).or_else(|| (busy == Some(Busy::Writing)).then(|| "Writing".to_owned()));
    let write_cause = write_cause(link)
        .or_else(|| (busy == Some(Busy::Reading)).then(|| "Reading".to_owned()))
        .or_else(|| (busy == Some(Busy::Writing)).then(|| "Writing".to_owned()))
        .or_else(|| {
            model
                .everything_locked()
                .then(|| "Everything locked".to_owned())
        })
        .or_else(|| (write_count == 0).then(|| "Nothing changed".to_owned()));
    let can_save = if model.is_file() {
        model.file.is_some()
    } else {
        model.read.is_some() || !model.edits.is_empty()
    };
    Bar {
        read: Control {
            enabled: read_cause.is_none(),
            busy: busy == Some(Busy::Reading),
            cause: read_cause,
        },
        write: link.owner.then_some(Control {
            enabled: write_cause.is_none(),
            busy: busy == Some(Busy::Writing),
            cause: write_cause,
        }),
        write_count,
        load: link.owner && !model.is_file(),
        save: Control {
            enabled: can_save,
            busy: false,
            cause: (!can_save).then(|| "Nothing to save".to_owned()),
        },
    }
}
