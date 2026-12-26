//! Draws the config link of a machine as the Connection group and the rows show it
//! (`ux-notes.md` 2.2, 2.3, 2.6).

use serde::Serialize;

use super::rows::{DiffRow, differences};
use super::section::Held;
use super::{Session, Write, WriteState};
use crate::session::output::view_json::{CheckTargetView, CheckView};

/// The most rows the block shows (`ux-notes.md` 2.3).
const BLOCK_ROWS: usize = 6;
/// The words of a config this Curvyo cannot read, on the Setup row and under the rows.
const NEEDS_NEWER_CURVYO: &str = "Needs a newer Curvyo to edit";
/// The cause of a greyed Export for such a config (S1b-C23).
pub(in crate::session) const EXPORT_NEEDS_NEWER_CURVYO: &str = "This machine needs a newer Curvyo";

/// The warn line of the Output checks for a config this Curvyo cannot read: no button.
pub(in crate::session) fn config_check(text: &str) -> CheckView {
    CheckView {
        severity: "warn",
        text: text.to_owned(),
        before: text.to_owned(),
        button: String::new(),
        after: String::new(),
        count: 1,
        target: CheckTargetView::None,
        action: None,
    }
}

#[derive(Debug, Serialize)]
struct Move {
    /// `ready`, or the cause the button is greyed with.
    greyed: Option<&'static str>,
}

#[derive(Debug, Serialize)]
struct SetupRow {
    value: String,
    #[serde(rename = "move", skip_serializing_if = "Option::is_none")]
    action: Option<Move>,
}

#[derive(Debug, Serialize)]
struct BlockView {
    sentence: String,
    rows: Vec<DiffRow>,
    more: usize,
}

#[derive(Debug, Serialize)]
struct WriteView {
    key: String,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// When the write reached this state (`Write::at_ms`).
    at_ms: i64,
}

#[derive(Debug, Serialize)]
struct View {
    /// `offer`: the connector holds none for this mode; `moved`: it holds one.
    standing: &'static str,
    connector: String,
    owner: bool,
    setup: SetupRow,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<BlockView>,
    /// Why the rows of 2.1 are read-only: `block`, `newer` or `member`.
    #[serde(skip_serializing_if = "Option::is_none")]
    locked: Option<&'static str>,
    /// The state line under the rows of a config this Curvyo cannot read.
    #[serde(skip_serializing_if = "Option::is_none")]
    state_line: Option<&'static str>,
    /// The word of the Program group's count: the connector's name for a moved machine.
    heading: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    export_cause: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    write: Option<WriteView>,
}

fn write_view(write: &Write) -> WriteView {
    WriteView {
        key: write.key.clone(),
        state: match write.state {
            WriteState::Writing => "writing",
            WriteState::Invalid(_) => "invalid",
            WriteState::Changed => "changed",
            WriteState::Lost => "lost",
        },
        text: match &write.state {
            WriteState::Invalid(text) => Some(text.clone()),
            _ => None,
        },
        at_ms: write.at_ms,
    }
}

impl Session {
    /// Why the rows of `ux-notes.md` 2.1 of machine `id` are read-only, in the words the rows
    /// carry as their description: the block of 2.3 stands, the connector's config is of a format
    /// this Curvyo cannot read, or this app is a member. `None` where they edit.
    #[must_use]
    pub(in crate::session) fn config_lock(&self, id: &str) -> Option<String> {
        let subject = self.config_subject(id)?;
        let link = self.config_links.links.get(id)?;
        match self.config_held(id, subject.values.mode())? {
            Held::Absent => None,
            Held::Newer | Held::Unreadable(_) => Some(NEEDS_NEWER_CURVYO.to_owned()),
            Held::Config(_) if !link.owner => Some("This app is a member".to_owned()),
            Held::Config(_) => self
                .config_block_stands(id)
                .then(|| format!("{} holds another setup", link.connector)),
        }
    }

    /// Marks the fields of machine `id` that the connector holds read-only, with the cause as
    /// their description (a text field, never a control that takes input then loses it).
    pub(in crate::session) fn config_lock_fields(
        &self,
        id: &str,
        fields: &mut [crate::session::machines::MachineFieldView],
    ) {
        let (Some(lock), Some(subject)) = (self.config_lock(id), self.config_subject(id)) else {
            return;
        };
        for field in fields {
            if super::rows::is_row_key(subject.values.mode(), field.key) {
                field.kind = crate::session::machines::FieldKind::Text;
                field.locked = Some(lock.clone());
            }
        }
    }

    /// Why Export job file is greyed for the machine record `id`: the connector holds a config
    /// this Curvyo cannot read (a newer format, or a key or field it does not know).
    #[must_use]
    pub(in crate::session) fn config_export_cause(&self, id: &str) -> Option<&'static str> {
        let subject = self.config_subject(id)?;
        matches!(
            self.config_held(id, subject.values.mode())?,
            Held::Newer | Held::Unreadable(_)
        )
        .then_some(EXPORT_NEEDS_NEWER_CURVYO)
    }

    /// Why Export job file is greyed for the active output page's machine, if a config this
    /// Curvyo cannot read is held for it.
    #[must_use]
    pub(in crate::session) fn page_config_export_cause(&self) -> Option<&'static str> {
        let id = self
            .active_cnc()
            .and_then(|page| page.copy.id)
            .or_else(|| self.active_copy().and_then(|c| c.read.copy.id))?;
        self.config_export_cause(&id)
    }

    /// The config link of machine `id` as JSON, `null` while the connector is out of reach (the
    /// Setup row is absent then, and the rows are the copy's, editable as today).
    #[must_use]
    pub fn machine_config_view_json(&self, id: &str) -> String {
        self.machine_config_view(id).map_or_else(
            || "null".to_owned(),
            |view| serde_json::to_string(&view).unwrap_or_else(|_| "null".to_owned()),
        )
    }

    /// The last write of machine `id` as JSON `{key, state, text?}`, `null` when none: it outlives
    /// the link, so the failure of an edit made while the connection dropped is still told
    /// (S1b-C14).
    #[must_use]
    pub fn machine_config_write_json(&self, id: &str) -> String {
        self.config_field_write(id).map_or_else(
            || "null".to_owned(),
            |w| serde_json::to_string(&w).unwrap_or_else(|_| "null".to_owned()),
        )
    }

    /// The last write of machine `id` when it was of one of `keys`, as the view of
    /// [`Self::machine_config_write_json`]: the Set up steps tell the write of their own rows.
    #[must_use]
    pub(in crate::session) fn config_write_of(
        &self,
        id: &str,
        keys: &[&str],
    ) -> Option<serde_json::Value> {
        let write = self.config_field_write(id)?;
        keys.contains(&write.key.as_str())
            .then(|| serde_json::to_value(write).ok())?
    }

    /// The write a field of machine `id` waits for: the last one, and `writing` too while the
    /// push of a stored one has not arrived, so the typed text stays until the stored text does.
    fn config_field_write(&self, id: &str) -> Option<WriteView> {
        if let Some(write) = self.config_links.writes.get(id) {
            return Some(write_view(write));
        }
        let link = self.config_links.links.get(id)?;
        link.awaiting.as_ref()?;
        Some(WriteView {
            key: link.awaiting_key.clone(),
            state: "writing",
            text: None,
            at_ms: 0,
        })
    }

    fn machine_config_view(&self, id: &str) -> Option<View> {
        let subject = self.config_subject(id)?;
        let link = self.config_links.links.get(id)?;
        let held = self.config_held(id, subject.values.mode())?;
        let name = self.record_name(id).unwrap_or_default();
        let connector = link.connector.clone();
        let mut view = View {
            standing: "offer",
            connector: connector.clone(),
            owner: link.owner,
            setup: SetupRow {
                value: "In this Curvyo".to_owned(),
                action: None,
            },
            block: None,
            locked: None,
            state_line: None,
            heading: "Curvyo".to_owned(),
            export_cause: None,
            write: self.config_links.writes.get(id).map(write_view),
        };
        match held {
            Held::Absent => {
                if link.owner {
                    view.setup.action = Some(Move {
                        greyed: link.unsupported.then_some("Needs a newer connector"),
                    });
                }
            }
            Held::Newer | Held::Unreadable(_) => {
                view.standing = "moved";
                view.setup.value = format!("On {connector} · needs a newer Curvyo to edit");
                view.locked = Some("newer");
                view.state_line = Some(NEEDS_NEWER_CURVYO);
                view.export_cause = Some(EXPORT_NEEDS_NEWER_CURVYO);
                view.heading.clone_from(&connector);
            }
            Held::Config(config) => {
                view.standing = "moved";
                view.setup.value = format!("On {connector}");
                view.heading.clone_from(&connector);
                if !link.owner {
                    view.locked = Some("member");
                } else if self.config_block_stands(id) {
                    let rows = differences(&subject.values, &config, &connector);
                    let more = rows.len().saturating_sub(BLOCK_ROWS);
                    view.block = Some(BlockView {
                        sentence: format!("{connector} holds another setup for {name}."),
                        rows: rows.into_iter().take(BLOCK_ROWS).collect(),
                        more,
                    });
                    view.locked = Some("block");
                }
            }
        }
        Some(view)
    }
}
