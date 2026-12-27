//! The hub's machine config (`specs/bkdk-canonical-machine-interface` S1b-C2, S1b-C3, S1b-C5,
//! S1b-C6, ADR x7wr decision 4): the stored file in memory, the connections that follow it, a
//! `SetMachineConfig` stored under one lock so that two owners never overwrite each other unseen.

use std::sync::mpsc::{Receiver, Sender, channel};

use curvyo_connector_core::canonical::StoredConfig;
use curvyo_connector_core::machine_config::{self, Held, Known};
use curvyo_connector_core::{ErrorCode, LogLevel, Message, Peer};
use serde_json::Value;

use super::{Hub, Inner};
use crate::admin_log::AdminEvent;
use crate::machine_config_store;

/// The stored config and the connections that follow it.
pub(super) struct ConfigState {
    held: Option<Held>,
    /// The connections that asked with `GetMachineConfig`, by connection number.
    subscribers: Vec<(u64, Sender<Message>)>,
}

/// Reads the stored file at the start and tells the job machine whether it is of a newer
/// format; the state, and why a file was dropped.
pub(super) fn start(
    state_dir: &std::path::Path,
    machine: &mut curvyo_connector_core::Machine,
) -> (ConfigState, Option<String>) {
    let loaded = machine_config_store::load(state_dir);
    let state = ConfigState {
        held: loaded.held,
        subscribers: Vec::new(),
    };
    state.tell(machine);
    (state, loaded.dropped)
}

impl Hub {
    /// Tells the job machine the configured add-ons, which a laser job's air marker is checked
    /// against when the job is taken.
    pub(super) fn tell_machine_addons(inner: &mut Inner) {
        let addons = match &inner.mode {
            super::HubMode::Configured(config) => config
                .addons
                .iter()
                .map(|a| (a.id.clone(), a.flow))
                .collect(),
            _ => Vec::new(),
        };
        inner.machine.set_addons(addons);
    }
}

impl ConfigState {
    /// Tells the job machine what the file holds: a newer format (a canonical job is refused), or
    /// the config it translates canonical jobs with and its `base` (`specs/bkdk` S1b-C9 to
    /// S1b-C12). A fresh machine knows nothing, so every rebuild and every `Set` tells it again.
    pub(super) fn tell(&self, machine: &mut curvyo_connector_core::Machine) {
        machine.set_config_newer(self.is_newer());
        let stored = self.held.as_ref().filter(|h| h.newer.is_none()).map(|h| {
            machine_config::read(&h.value).map(|config| StoredConfig {
                config,
                base: h.base.clone(),
            })
        });
        // A file that does not read here (a key this connector does not know) never falls back to
        // the defaults: a canonical job is refused (S1b-C23).
        let unreadable = self.held.as_ref().is_some_and(|h| h.unreadable);
        machine.set_config_unreadable(unreadable || matches!(stored, Some(Err(_))));
        machine.set_machine_config(stored.and_then(Result::ok));
    }

    /// Whether the stored file is of a newer format than this connector reads.
    pub(super) fn is_newer(&self) -> bool {
        self.held.as_ref().is_some_and(|h| h.newer.is_some())
    }

    /// The answer and push form: both fields `null` while there is no file.
    fn message(&self) -> Message {
        Message::MachineConfig {
            config: self.held.as_ref().map(|h| h.value.clone()),
            base: self.held.as_ref().map(|h| h.base.clone()),
        }
    }
}

fn error(code: ErrorCode, message: impl Into<String>) -> Message {
    Message::Error {
        code,
        message: message.into(),
    }
}

impl Hub {
    /// The answer to `GetMachineConfig`, and the receiver of every change after it that another
    /// connection makes.
    pub fn subscribe_machine_config(&self, connection: u64) -> (Message, Receiver<Message>) {
        let mut inner = self.lock();
        let (sender, receiver) = channel();
        inner.machine_config.subscribers.push((connection, sender));
        (inner.machine_config.message(), receiver)
    }

    /// The config as stored now.
    #[must_use]
    pub fn machine_config(&self) -> Message {
        self.lock().machine_config.message()
    }

    /// An owner's `SetMachineConfig` (the access table judged the role already): the messages to
    /// send back in order. The config is read (format, fields, ranges), checked against the
    /// travel and the dialect keys the connector knows, compared with the stored file's `base`,
    /// then written before the answer; the other connections that follow the config get the same
    /// `MachineConfig`, the caller gets it as the answer only.
    pub fn set_machine_config(
        &self,
        config: &Value,
        base: Option<&str>,
        peer: &Peer,
        connection: u64,
    ) -> Vec<Message> {
        let mut inner = self.lock();
        let (text, held) = match Self::accept_config(&inner, config, base) {
            Ok(done) => done,
            Err(refusal) => return refusal,
        };
        if let Err(e) = machine_config_store::write(&self.settings.state_dir, &text) {
            let _ = inner.notices.send_at(
                LogLevel::Error,
                format!("Cannot store the machine config: {e}"),
            );
            return vec![error(
                ErrorCode::WrongState,
                "The machine config was not stored.",
            )];
        }
        self.append_admin(
            &inner,
            &peer.name,
            &AdminEvent::MachineConfigSet {
                base: held.base.clone(),
            },
        );
        let inner = &mut *inner;
        inner.machine_config.held = Some(held);
        inner.machine_config.tell(&mut inner.machine);
        Self::config_stored(inner);
        let answer = inner.machine_config.message();
        inner
            .machine_config
            .subscribers
            .retain(|(from, sender)| *from == connection || sender.send(answer.clone()).is_ok());
        vec![answer]
    }

    /// The file text and the held config of a `SetMachineConfig` that passes every rule, or the
    /// messages that refuse it.
    fn accept_config(
        inner: &Inner,
        config: &Value,
        base: Option<&str>,
    ) -> Result<(String, Held), Vec<Message>> {
        let invalid = |text: String| vec![error(ErrorCode::InvalidConfig, text)];
        let typed = machine_config::read(config).map_err(|r| invalid(r.0))?;
        let known = Known {
            travel: inner.machine.travel(),
            dialect_keys: inner.info.as_ref().and_then(|i| i.dialect_keys.as_deref()),
            controller: inner.info.as_ref().map_or("", |i| i.name.as_str()),
        };
        machine_config::check(&typed, &known).map_err(|r| invalid(r.0))?;
        if let Some(found) = inner.machine_config.held.as_ref().and_then(|h| h.newer) {
            // The file stays as it is: a downgraded connector never rewrites what it cannot read.
            return Err(invalid(machine_config::stored_newer(found).0));
        }
        let stored = inner.machine_config.held.as_ref().map(|h| h.base.as_str());
        if stored != base {
            return Err(vec![
                error(ErrorCode::ConfigChanged, "Changed by another owner"),
                inner.machine_config.message(),
            ]);
        }
        machine_config::file_text(&typed).map_err(|r| invalid(r.0))
    }

    /// What a start found: a dropped `machine-config.json` is named in `admin.log`.
    pub(super) fn log_machine_config_restore(&self, dropped: Option<&str>) {
        let Ok(inner) = self.inner.lock() else { return };
        if let Some(detail) = dropped {
            let event = AdminEvent::MachineConfigDropped {
                detail: detail.to_owned(),
            };
            self.append_admin(&inner, "", &event);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::{ControllerChoice, HubSettings, StartRule};
    use super::*;

    /// S1b-C6: a rebuilt machine (`ApplyConfig`, a controller change) still knows the stored file
    /// is of a newer format, and a Set that replaces it clears the flag on the new machine.
    #[test]
    fn a_rebuilt_machine_still_refuses_canonical_jobs_for_a_newer_stored_config() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(machine_config_store::MACHINE_CONFIG_FILE),
            "{\"format\":7}",
        )
        .unwrap();
        let identity = crate::identity::load_or_create(dir.path()).unwrap();
        let (hub, _notices) = Hub::new(
            HubSettings {
                state_dir: dir.path().to_owned(),
                controller: ControllerChoice::None,
                require_local_start: false,
                connector_name: "workshop-pi".into(),
                spki: identity.spki,
            },
            Instant::now(),
        );
        let mut inner = hub.lock();
        assert!(inner.machine.config_newer());
        hub.rebuild(
            &mut inner,
            &ControllerChoice::None,
            StartRule::OwnerConfirms,
        );
        assert!(inner.machine.config_newer(), "the rebuild forgot the flag");
    }

    /// S1b-C23: a stored file that names a dialect key this connector does not know is held, not
    /// moved aside, and the machine refuses canonical jobs instead of translating with another
    /// dialect, also after a rebuild.
    #[test]
    fn a_stored_dialect_key_the_connector_does_not_know_refuses_canonical_jobs() {
        let dir = tempfile::tempdir().unwrap();
        let text = "{\"format\":1,\"spindle\":{\"dialect\":\"mill-future\"}}";
        std::fs::write(
            dir.path().join(machine_config_store::MACHINE_CONFIG_FILE),
            text,
        )
        .unwrap();
        let identity = crate::identity::load_or_create(dir.path()).unwrap();
        let (hub, _notices) = Hub::new(
            HubSettings {
                state_dir: dir.path().to_owned(),
                controller: ControllerChoice::None,
                require_local_start: false,
                connector_name: "workshop-pi".into(),
                spki: identity.spki,
            },
            Instant::now(),
        );
        let mut inner = hub.lock();
        assert!(inner.machine.config_unreadable());
        assert!(!dir.path().join(machine_config_store::DAMAGED_FILE).exists());
        hub.rebuild(
            &mut inner,
            &ControllerChoice::None,
            StartRule::OwnerConfirms,
        );
        assert!(inner.machine.config_unreadable(), "the rebuild forgot it");
    }
}
