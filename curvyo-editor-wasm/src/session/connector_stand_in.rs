//! The connector's side of a send, for the session tests (`specs/bkdk-canonical-machine-interface`
//! S1b-C20): a job machine of the controller's family that holds a machine config, is announced
//! the job as the app handed it out and says what it holds then.

use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, sha256_hex};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMap, JobMode, Machine, Message, Options, Peer, Role, Uuid,
};
use machine_formats_core::gcode::MachineConfig;

use super::output::SentJobFile;

/// What the connector holds after the send: the text it streams and the map it kept.
pub(crate) struct Held {
    /// The job as the machine holds it (translated for a canonical job).
    pub text: String,
    /// The messages the connector refused with, as text.
    pub refusals: Vec<String>,
    /// The map the connector kept, its blocks already mapped to output lines.
    pub map: Option<JobMap>,
}

/// `sent` announced to a machine of `family` whose controller reports `s_max` and which holds
/// `config` (`None`: no config file at all), then its map.
pub(crate) fn connector_takes(
    sent: &SentJobFile,
    config: Option<MachineConfig>,
    family: Family,
    s_max: u32,
) -> Held {
    connector_takes_with(sent, config, family, s_max, Vec::new())
}

/// [`connector_takes`] for a connector that has the add-ons `addons` (id and whether it takes
/// flow steps), which a hook output names (`specs/bkdk` S2b-C6).
pub(crate) fn connector_takes_with(
    sent: &SentJobFile,
    config: Option<MachineConfig>,
    family: Family,
    s_max: u32,
    addons: Vec<(String, bool)>,
) -> Held {
    let mode = match sent.shape.mode_word() {
        Some("laser") => JobMode::Laser,
        _ => JobMode::Spindle,
    };
    let mut machine = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(mode))
        .of_family(family);
    machine.handle(Event::ControllerConnected);
    machine.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(s_max),
    }));
    machine.set_addons(addons);
    machine.set_machine_config(config.map(|config| StoredConfig {
        config,
        base: "base".to_owned(),
    }));
    let peer = Peer::new("Laptop", Role::Owner);
    let id = Uuid::from_u128(21);
    let text = String::from_utf8(sent.bytes.clone()).expect("the job is text");
    let mut refusals = Vec::new();
    let mut note = |out: &curvyo_connector_core::Output| {
        for message in &out.messages {
            if matches!(message, Message::JobRejected { .. } | Message::Error { .. }) {
                refusals.push(format!("{message:?}"));
            }
        }
    };
    let out = machine.handle(Event::Message(
        Message::SubmitJob {
            job_id: id,
            name: sent.name.clone(),
            kind: JobKind::Job,
            dialect: sent.shape.dialect,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(&text),
            step_um: sent.step_um,
            tools: sent.tools.clone(),
            looped: false,
            replaces: None,
        },
        peer.clone(),
    ));
    note(&out);
    for (index, chunk) in text.as_bytes().chunks(100_000).enumerate() {
        let out = machine.handle(Event::Message(
            Message::JobChunk {
                job_id: id,
                index: u32::try_from(index).expect("few chunks"),
                text: String::from_utf8(chunk.to_vec()).expect("printable ASCII"),
            },
            peer.clone(),
        ));
        note(&out);
    }
    if let Some(map) = &sent.map {
        let out = machine.handle(Event::Message(
            Message::SubmitJobMap {
                job_id: id,
                map: map.clone(),
            },
            peer,
        ));
        note(&out);
    }
    Held {
        text: machine
            .held_job()
            .map(|job| job.text.to_string())
            .unwrap_or_default(),
        refusals,
        map: machine.stored().current.and_then(|c| c.entry.map),
    }
}
