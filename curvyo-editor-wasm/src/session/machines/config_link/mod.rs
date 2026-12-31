//! Keeps in memory what the connectors hold of the connected machines' configs
//! (`specs/bkdk-canonical-machine-interface` S1b-C13 to S1b-C19, ADR x7wr decision 7; Frage hcqq
//! B), the one fact the rest of this module reads. Nothing is stored for it: no `base`, no
//! "moved" mark.

mod history;
mod no_outputs;
mod outputs;
#[cfg(test)]
mod outputs_tests;
mod pocket;
#[cfg(test)]
mod round4_tests;
mod route;
mod rows;
mod section;
mod send;
#[cfg(test)]
mod tests;
mod view;

use std::collections::HashMap;

use curvyo_laser_core::LibraryWrite;
use serde_json::{Value, json};

use super::super::Session;
pub(in crate::session) use no_outputs::takes_no_outputs;
pub(in crate::session) use outputs::cause_text;
pub(in crate::session) use section::Mode;
use section::{Held, Values, held_section};
pub(in crate::session) use view::config_check;

/// The connector's answer of one machine, as the last `MachineConfig` said it.
#[allow(clippy::struct_excessive_bools)] // independent facts of one answer, not a state machine
#[derive(Debug, Clone)]
struct Link {
    /// The config the connector holds, `None` when it holds no file at all.
    raw: Option<Value>,
    /// The SHA-256 of that file.
    base: Option<String>,
    /// The connector predates the config (`UnknownType`, S1b-C7).
    unsupported: bool,
    /// This app is an owner of the connector.
    owner: bool,
    /// The connector's name, for "On workshop-pi".
    connector: String,
    /// The first answer of this connection was compared with the copy (S1b-C19: once).
    compared: bool,
    /// The copy differed from the connector's section at that comparison and the owner has not
    /// picked.
    block: bool,
    /// The `base` a stored answer named, while its push has not arrived yet.
    awaiting: Option<String>,
    /// The row key of the write that answer ended, for the field that waits for the push.
    awaiting_key: String,
}

/// An edit that was made while a write of its machine was in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Queued {
    id: String,
    key: String,
    text: String,
}

/// An edit or a Move on its way to the connector.
#[derive(Debug, Clone, PartialEq)]
struct Outgoing {
    id: String,
    config: Value,
    base: Option<String>,
}

/// Where the last write of a machine stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum WriteState {
    Writing,
    Invalid(String),
    Changed,
    Lost,
}

/// The write the machine's rows wait for or the last one that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Write {
    key: String,
    state: WriteState,
    /// When the connector's answer (or the lost connection) put the write in its state; 0 while
    /// it is on its way and for a refusal, which are not timed. The 3 s alerts count from it.
    at_ms: i64,
}

/// The configs the connected connectors hold, by machine record id.
#[derive(Debug, Default)]
pub(in crate::session) struct ConfigLinks {
    links: HashMap<String, Link>,
    outgoing: Option<Outgoing>,
    writes: HashMap<String, Write>,
    queued: Vec<Queued>,
    /// The machine config versions each connector reads (`formats.config` in `Machines`).
    formats: HashMap<String, Vec<u32>>,
}

/// A machine record of a family that has a config: its values (the mode follows from them).
struct Subject {
    values: Values,
}

impl Session {
    fn config_subject(&self, id: &str) -> Option<Subject> {
        if let Some(p) = self.manufacturing.machine.profiles.find(id)
            && self.manufacturing.machine.profiles.is_user(id)
        {
            return Some(Subject {
                values: Values::Laser(Box::new(p.values.clone())),
            });
        }
        // The store holds only the maker's own CNC machines; the built-ins are not in it.
        self.manufacturing.cnc.find(id).map(|p| Subject {
            values: Values::Cnc(Box::new(p.values.clone())),
        })
    }

    /// What the connector holds for the job mode of machine `id`: `None` while it is out of
    /// reach or answered nothing yet.
    fn config_held(&self, id: &str, mode: Mode) -> Option<Held> {
        let link = self.config_links.links.get(id)?;
        Some(if link.unsupported {
            Held::Absent
        } else {
            held_section(link.raw.as_ref(), mode)
        })
    }

    /// Whether the block of 2.3 stands for machine `id`: the copy differs from the connector's
    /// section and the owner has not picked.
    fn config_block_stands(&self, id: &str) -> bool {
        let (Some(subject), Some(link)) =
            (self.config_subject(id), self.config_links.links.get(id))
        else {
            return false;
        };
        link.block
            && matches!(
                self.config_held(id, subject.values.mode()),
                Some(Held::Config(config)) if subject.values.with(&config) != subject.values
            )
    }

    /// Whether a write of machine `id` waits for the connector's answer, or its push.
    pub(in crate::session) fn config_write_in_flight(&self, id: &str) -> bool {
        self.config_links
            .writes
            .get(id)
            .is_some_and(|w| w.state == WriteState::Writing)
            || self
                .config_links
                .links
                .get(id)
                .is_some_and(|l| l.awaiting.is_some())
    }

    /// Whether machine `id` is connected and the connector holds its mode's section, with no
    /// block standing: its rows are the connector's, so an undo passes over their edits (an
    /// owner and a member alike, S1b-C27).
    fn config_moved(&self, id: &str) -> bool {
        let Some(subject) = self.config_subject(id) else {
            return false;
        };
        matches!(
            self.config_held(id, subject.values.mode()),
            Some(Held::Config(_))
        ) && !self.config_block_stands(id)
    }

    /// The connector's answer for machine `id` (a `MachineConfig` message as JSON, or the word
    /// `unsupported`), taken as this connection's current word. The first answer of a connection
    /// is compared with the copy once: equal, nothing happens; different, an owner picks (the
    /// block, the copy stays untouched) and a member takes it silently. Every later answer
    /// replaces the copy without asking unless the block stands. Whether the copy changed.
    pub fn connector_config_take(
        &mut self,
        id: &str,
        answer: &str,
        owner: bool,
        connector: &str,
        now_ms: i64,
    ) -> bool {
        if self.config_subject(id).is_none() {
            return false;
        }
        let (raw, base, unsupported) = if answer == "unsupported" {
            (None, None, true)
        } else {
            let Ok(message) = serde_json::from_str::<Value>(answer) else {
                return false;
            };
            (
                message.get("config").filter(|c| !c.is_null()).cloned(),
                message
                    .get("base")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                false,
            )
        };
        // A push that adds the mode's section to a connection that saw none is as good as a first
        // answer: the owner's copy is not replaced silently (architect should 7).
        let mode = self.config_subject(id).map(|s| s.values.mode());
        let before_absent = mode.is_none_or(|mode| {
            self.config_links.links.get(id).is_none_or(|l| {
                l.unsupported || matches!(held_section(l.raw.as_ref(), mode), Held::Absent)
            })
        });
        let adds_section = before_absent
            && mode.is_some_and(|mode| !matches!(held_section(raw.as_ref(), mode), Held::Absent));
        let link = self
            .config_links
            .links
            .entry(id.to_owned())
            .or_insert(Link {
                raw: None,
                base: None,
                unsupported: false,
                owner,
                connector: connector.to_owned(),
                compared: false,
                block: false,
                awaiting: None,
                awaiting_key: String::new(),
            });
        link.raw = raw;
        link.base = base;
        if link.awaiting == link.base {
            link.awaiting = None;
        }
        link.unsupported = unsupported;
        link.owner = owner;
        connector.clone_into(&mut link.connector);
        let compared = std::mem::replace(&mut link.compared, true);
        let changed = self.config_take_current(id, !compared || adds_section, now_ms);
        self.config_replay_if_current(id);
        changed
    }

    /// The current answer against the copy; `first` is the connection's first answer.
    fn config_take_current(&mut self, id: &str, first: bool, now_ms: i64) -> bool {
        let Some(subject) = self.config_subject(id) else {
            return false;
        };
        let Some(Held::Config(config)) = self.config_held(id, subject.values.mode()) else {
            if let Some(link) = self.config_links.links.get_mut(id) {
                link.block = false;
            }
            return false;
        };
        if subject.values.with(&config) == subject.values {
            if let Some(link) = self.config_links.links.get_mut(id) {
                link.block = false;
            }
            return false;
        }
        let owner = self.config_links.links.get(id).is_some_and(|l| l.owner);
        let standing_block = self.config_links.links.get(id).is_some_and(|l| l.block);
        if standing_block || (first && owner) {
            // The copy stays untouched until the owner picks (S1b-C19), whatever later pushes say.
            if let Some(link) = self.config_links.links.get_mut(id) {
                link.block = true;
            }
            return false;
        }
        self.config_replace_copy(id, &config, now_ms)
    }

    /// The connection of machine `id` ended or never was: the row is absent and the copy edits as
    /// today (Frage hcqq B).
    pub fn connector_config_lost(&mut self, id: &str, now_ms: i64) {
        self.config_links.links.remove(id);
        self.config_links.formats.remove(id);
        // A write that was on its way fails with the connection: its line stays (S1b-C14).
        if let Some(write) = self.config_links.writes.get_mut(id)
            && write.state == WriteState::Writing
        {
            write.state = WriteState::Lost;
            write.at_ms = now_ms;
        }
        self.config_links.queued.retain(|q| q.id != id);
        if self
            .config_links
            .outgoing
            .as_ref()
            .is_some_and(|o| o.id == id)
        {
            self.config_links.outgoing = None;
        }
    }

    /// The record of machine `id` takes the config's rows; the pages that equalled it are
    /// offered the update (S1b-C13, Frage vg4t B). Whether the copy changed. Equal content
    /// writes nothing and leaves an earlier offer as it is.
    fn config_replace_copy(
        &mut self,
        id: &str,
        config: &machine_formats_core::gcode::MachineConfig,
        now_ms: i64,
    ) -> bool {
        let Some(subject) = self.config_subject(id) else {
            return false;
        };
        let next = subject.values.with(config);
        if next == subject.values {
            return false;
        }
        let Some(family) = self.family_of_record(id) else {
            return false;
        };
        let offered = self.pages_matching(family, id);
        match next {
            Values::Laser(values) => {
                let machine = &mut self.manufacturing.machine;
                let Some(mut profile) = machine.profiles.find(id).cloned() else {
                    return false;
                };
                profile.values = *values;
                if let Some(write) = machine.profiles.update_record(id, profile, now_ms) {
                    machine.push_library_write(write);
                }
            }
            Values::Cnc(values) => {
                let Some(mut profile) = self.manufacturing.cnc.find(id).cloned() else {
                    return false;
                };
                profile.values = *values;
                profile.modified = now_ms;
                let text = crate::session::cnc::write_record(&profile);
                self.manufacturing.cnc.put(profile);
                self.manufacturing.machine.queue(LibraryWrite::Write {
                    id: id.to_owned(),
                    text,
                });
            }
        }
        self.follow_offer_after(family, id, offered);
        true
    }

    /// Keep the connector's (S1b-C19, Frage 9xh5 C): the copy takes the connector's rows. Whether
    /// it changed.
    pub fn machine_config_keep(&mut self, id: &str, now_ms: i64) -> bool {
        if !self.config_block_stands(id) {
            return false;
        }
        let Some(subject) = self.config_subject(id) else {
            return false;
        };
        let Some(Held::Config(config)) = self.config_held(id, subject.values.mode()) else {
            return false;
        };
        if let Some(link) = self.config_links.links.get_mut(id) {
            link.block = false;
        }
        self.config_replace_copy(id, &config, now_ms)
    }

    /// Move (S1b-C18, `ux-notes.md` 2.2): the `SetMachineConfig` that adds this machine's mode
    /// section to the sections the connector holds, on the current `base`, as JSON
    /// `{"config", "base"}`; the profile's values stay as they are and become the copy.
    ///
    /// # Errors
    /// The words when Move is not offered: no connection, a member, an older connector, or a
    /// section the connector already holds.
    pub fn machine_config_move(&mut self, id: &str) -> Result<String, String> {
        let subject = self.config_subject(id).ok_or_else(String::new)?;
        let link = self.config_links.links.get(id).ok_or_else(String::new)?;
        if !link.owner {
            return Err("this app is a member".to_owned());
        }
        if link.unsupported {
            return Err("Needs a newer connector".to_owned());
        }
        if self.config_write_in_flight(id) {
            // A second press while the first write is in flight sends nothing.
            return Err(String::new());
        }
        if !matches!(
            self.config_held(id, subject.values.mode()),
            Some(Held::Absent)
        ) {
            // The connector holds this mode's section now: another owner moved it first.
            return Err("Changed by another owner".to_owned());
        }
        let config = self
            .config_move_whole(id, &subject.values)
            .unwrap_or_else(|| {
                let mut config = link.raw.clone().unwrap_or_else(|| json!({ "format": 1 }));
                config[subject.values.mode().key()] = subject.values.section();
                config
            });
        let base = link.base.clone();
        self.config_links.writes.insert(
            id.to_owned(),
            Write {
                key: "move".to_owned(),
                state: WriteState::Writing,
                at_ms: 0,
            },
        );
        Ok(json!({ "config": config, "base": base }).to_string())
    }

    /// The edit waiting to go to the connector, once, as JSON `{"profileId", "config", "base"}`;
    /// empty when none waits.
    pub fn machine_config_outgoing_json(&mut self) -> String {
        self.config_links
            .outgoing
            .take()
            .map_or_else(String::new, |o| {
                json!({ "profileId": o.id, "config": o.config, "base": o.base }).to_string()
            })
    }

    /// The connector's answer to a write of machine `id` (a Move or an edit) as the app's command
    /// words it: `stored` with the `MachineConfig`, `invalid` with its words, `changed`,
    /// `ownerRequired`, `unsupported`, or anything else for a connection that failed. It sets only
    /// the write's state: the copy and the `base` come from the watcher's push alone, which is
    /// ordered, so a late answer never puts an older copy back. An edit that was made while the
    /// write was in flight goes out once the push of a stored write has arrived; after any other
    /// answer it is dropped with the failure shown.
    pub fn machine_config_answer(&mut self, id: &str, answer: &str, now_ms: i64) {
        let Ok(answer) = serde_json::from_str::<Value>(answer) else {
            return;
        };
        // An answer to a write that is no longer on its way (the connection dropped and the
        // write was marked lost) changes nothing.
        let Some(key) = self
            .config_links
            .writes
            .get(id)
            .filter(|w| w.state == WriteState::Writing)
            .map(|w| w.key.clone())
        else {
            return;
        };
        let kind = answer.get("kind").and_then(Value::as_str);
        let state = match kind {
            Some("stored") => None,
            Some("invalid") => Some(WriteState::Invalid(
                answer
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            )),
            Some("changed") => Some(WriteState::Changed),
            Some("ownerRequired") => Some(WriteState::Invalid("this app is a member".to_owned())),
            Some("unsupported") => Some(WriteState::Invalid("Needs a newer connector".to_owned())),
            _ => Some(WriteState::Lost),
        };
        if let Some(state) = state {
            self.config_links.writes.insert(
                id.to_owned(),
                Write {
                    key,
                    state,
                    at_ms: now_ms,
                },
            );
            self.config_links.queued.retain(|q| q.id != id);
            return;
        }
        self.config_links.writes.remove(id);
        let stored = answer
            .get("config")
            .and_then(|m| m.get("base"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(link) = self.config_links.links.get_mut(id) {
            link.awaiting = stored.filter(|b| link.base.as_deref() != Some(b));
            link.awaiting_key = key;
        }
        self.config_replay_if_current(id);
    }

    /// The edits queued behind a stored write go out once the copy and `base` are the stored
    /// ones (the push has arrived).
    fn config_replay_if_current(&mut self, id: &str) {
        if !self.config_links.links.contains_key(id) || self.config_write_in_flight(id) {
            return;
        }
        let queued: Vec<Queued> = {
            let (mine, rest) = std::mem::take(&mut self.config_links.queued)
                .into_iter()
                .partition(|q| q.id == id);
            self.config_links.queued = rest;
            mine
        };
        for (n, edit) in queued.iter().enumerate() {
            match self.route_config_edit(id, &edit.key, &edit.text) {
                Some(Err(text)) => {
                    self.config_links.writes.insert(
                        id.to_owned(),
                        Write {
                            key: edit.key.clone(),
                            state: WriteState::Invalid(text),
                            at_ms: 0,
                        },
                    );
                    return;
                }
                _ if self.config_write_in_flight(id) => {
                    // The next one waits behind this write.
                    self.config_links
                        .queued
                        .extend(queued[n + 1..].iter().cloned());
                    return;
                }
                _ => {}
            }
        }
    }
}
