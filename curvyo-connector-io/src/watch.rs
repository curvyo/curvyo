//! The app's standing connection while the Machine block is shown: pushes of the connector's
//! status, and a new try every few seconds after the connection drops (Q16).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use curvyo_connector_core::{ControllerInfo, ErrorCode, MachineSummary, Message, State};

use crate::client::{CONNECT_TIMEOUT, ClientError, Connection, open_paired};
use crate::frames::Frame;
use crate::spki::SpkiHash;
use crate::token::Token;

/// What the watcher reports.
#[derive(Debug, Clone, PartialEq)]
pub enum WatchEvent {
    /// A `Status`, the first one right after connecting.
    Status(Message),
    /// A `JobList`: the first one right after connecting, then every change (`specs/0132`).
    JobList(Message),
    /// The maintenance tasks: the answer to the first ask, then every change
    /// (`specs/zxzg-machine-maintenance`).
    Service(Message),
    /// The connector answered the ask for the tasks with `UnknownType`: it predates maintenance.
    ServiceUnsupported,
    /// The add-ons the connector drives by hooks: the answer to `GetAddons`, then every change
    /// (`specs/qg91-machine-heads` criterion 43).
    Addons(Message),
    /// The connector answered `GetAddons` with `UnknownType`: it predates add-ons (criterion 44).
    AddonsUnsupported,
    /// The machine config the connector holds: the answer to `GetMachineConfig`, then every
    /// change (`specs/bkdk-canonical-machine-interface` S1b-C3, S1b-C13).
    MachineConfig(Message),
    /// The connector answered `GetMachineConfig` with `UnknownType`: it predates the config
    /// (S1b-C7), so the app treats the machine as holding none.
    MachineConfigUnsupported,
    /// The machine's tool table the connector holds: the answer to `GetToolTable`, then every change
    /// (`specs/cac8` slice 4 criterion 22).
    ToolTable(Message),
    /// The connector answered `GetToolTable` with `UnknownType`: it predates the tool table (criterion 21).
    ToolTableUnsupported,
    /// The connector's machines changed (`specs/0177` criterion 22).
    Machines(Vec<MachineSummary>),
    /// The controller changed (identified, lost): what the next `Machines` says.
    Controller(Option<ControllerInfo>),
    /// The connection dropped; the watcher will try again.
    Lost,
    /// A try failed; the watcher will try again unless the error is final.
    Failed(ClientError),
}

fn is_final(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::KeyChanged { .. }
            | ClientError::NoLongerPaired
            | ClientError::ProtocolMismatch { .. }
            | ClientError::NoMachinePicked
            | ClientError::MachineRemoved
    )
}

/// What the watcher asked for after the first `Status`, in order: an older connector answers
/// each ask it does not know with `UnknownType`, in the order asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Service,
    Addons,
    MachineConfig,
    ToolTable,
}

/// The event a frame of the tasks or the add-ons makes, or the "unknown type" an older connector
/// answers the oldest open ask with (the watcher sends no other message, so no other error is
/// meant). `asks` are the asks still unanswered.
fn service_event(message: &Message, asks: &mut Vec<Ask>) -> Option<WatchEvent> {
    match message {
        Message::ServiceTasks { .. } => {
            asks.retain(|a| *a != Ask::Service);
            Some(WatchEvent::Service(message.clone()))
        }
        Message::Addons { .. } => {
            asks.retain(|a| *a != Ask::Addons);
            Some(WatchEvent::Addons(message.clone()))
        }
        Message::MachineConfig { .. } => {
            asks.retain(|a| *a != Ask::MachineConfig);
            Some(WatchEvent::MachineConfig(message.clone()))
        }
        Message::ToolTable { .. } => {
            asks.retain(|a| *a != Ask::ToolTable);
            Some(WatchEvent::ToolTable(message.clone()))
        }
        Message::Error {
            code: ErrorCode::UnknownType,
            ..
        } => match (!asks.is_empty()).then(|| asks.remove(0)) {
            Some(Ask::Addons) => Some(WatchEvent::AddonsUnsupported),
            Some(Ask::MachineConfig) => Some(WatchEvent::MachineConfigUnsupported),
            Some(Ask::ToolTable) => Some(WatchEvent::ToolTableUnsupported),
            Some(Ask::Service) | None => Some(WatchEvent::ServiceUnsupported),
        },
        _ => None,
    }
}

fn pause(period: Duration, stop: &AtomicBool) {
    let until = Instant::now() + period;
    while Instant::now() < until && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(20).min(period));
    }
}

/// Whether `status` is a state in which a job or a homing is in flight (`Receiving` to `Paused`,
/// `Homing`).
fn is_active(status: &Message) -> bool {
    matches!(
        status,
        Message::Status {
            state: State::Receiving
                | State::Ready
                | State::AwaitingLocalStart
                | State::Homing
                | State::Running
                | State::Paused,
            ..
        }
    )
}

/// Watches the connector at `address` until `stop` is set or a final error (changed key, revoked
/// token, other protocol, no such machine) is reported. `retry` is the pause between tries. It tries again only
/// while the last status it saw had a job in flight or `send_pending` says a send awaits its
/// answer (`specs/0125` B5); otherwise a drop or a failed read is reported once and the watcher
/// ends, so an idle connector is never polled.
pub fn watch(
    address: &str,
    spki: SpkiHash,
    token: &Token,
    retry: Duration,
    stop: &AtomicBool,
    send_pending: &dyn Fn() -> bool,
    on_event: impl FnMut(WatchEvent),
) {
    let held = std::cell::RefCell::new(Token::from_hex(&token.to_hex()));
    let dial = || {
        // Taken for the try and put back, so the cell is free while the connector answers.
        let token = held.take().ok_or(ClientError::NoLongerPaired)?;
        let opened = open_paired(address, spki, &token, CONNECT_TIMEOUT);
        held.replace(Some(token));
        let (mut connection, status) = opened?;
        if let Some(renewed) = connection.renewed.take() {
            held.replace(Some(renewed));
        }
        Ok((connection, status))
    };
    watch_with(&dial, retry, stop, send_pending, on_event);
}

/// Opens the watched machine's connection, logged in, with its first `Status`.
pub type Dial<'a> = &'a dyn Fn() -> Result<(Connection, Message), ClientError>;

/// [`watch`] with the caller's own way to connect: `dial` is called for every try, so a pairing
/// renewed on another connection is the one the next try uses (`specs/yccg-cloud` criterion 80).
pub fn watch_with(
    dial: Dial<'_>,
    retry: Duration,
    stop: &AtomicBool,
    send_pending: &dyn Fn() -> bool,
    mut on_event: impl FnMut(WatchEvent),
) {
    let mut active = false;
    while !stop.load(Ordering::Relaxed) {
        match dial() {
            Ok((mut connection, status)) => {
                active = is_active(&status);
                on_event(WatchEvent::Machines(connection.machines.clone()));
                let first_list = connection.job_list.take();
                on_event(WatchEvent::Status(status));
                let mut controller = connection.greeting.controller.clone();
                if let Some(list) = first_list {
                    on_event(WatchEvent::JobList(list));
                }
                // A failed send shows as the lost connection at the next read.
                let _ = connection.send(&Message::GetServiceTasks { units: true });
                let _ = connection.send(&Message::GetAddons);
                let _ = connection.send(&Message::GetMachineConfig);
                let _ = connection.send(&Message::GetToolTable);
                let mut asks = vec![
                    Ask::Service,
                    Ask::Addons,
                    Ask::MachineConfig,
                    Ask::ToolTable,
                ];
                let ended = loop {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    match connection.try_recv(Instant::now() + Duration::from_millis(100)) {
                        Ok(Some(Frame::Core(status @ Message::Status { .. }))) => {
                            active = is_active(&status);
                            on_event(WatchEvent::Status(status));
                        }
                        Ok(Some(Frame::Core(list @ Message::JobList { .. }))) => {
                            on_event(WatchEvent::JobList(list));
                        }
                        Ok(Some(Frame::Core(Message::Machines { machines }))) => {
                            on_event(WatchEvent::Machines(machines));
                            if connection.machine().is_some()
                                && connection.listed_machine().is_none()
                            {
                                on_event(WatchEvent::Failed(ClientError::MachineRemoved));
                                return;
                            }
                            if connection.greeting.controller != controller {
                                controller.clone_from(&connection.greeting.controller);
                                on_event(WatchEvent::Controller(controller.clone()));
                            }
                        }
                        Ok(Some(Frame::Core(other))) => {
                            if let Some(event) = service_event(&other, &mut asks) {
                                on_event(event);
                            }
                        }
                        Ok(_) => {}
                        Err(e) => break e,
                    }
                };
                let _ = ended;
                on_event(WatchEvent::Lost);
            }
            Err(e) => {
                let end = is_final(&e);
                on_event(WatchEvent::Failed(e));
                if end {
                    return;
                }
            }
        }
        if !(active || send_pending()) {
            return;
        }
        pause(retry, stop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tasks_and_an_older_connectors_unknown_type_are_events_and_nothing_else_is() {
        let tasks = Message::ServiceTasks {
            units: true,
            tasks: Vec::new(),
            unit_tasks: Vec::new(),
        };
        let mut asks = vec![Ask::Service, Ask::Addons, Ask::MachineConfig];
        assert_eq!(
            service_event(&tasks, &mut asks),
            Some(WatchEvent::Service(tasks.clone()))
        );
        let unknown = Message::Error {
            code: ErrorCode::UnknownType,
            message: "no".into(),
        };
        assert_eq!(
            service_event(&unknown, &mut asks),
            Some(WatchEvent::AddonsUnsupported),
            "specs/qg91-machine-heads criterion 44: a connector with tasks but no add-ons"
        );
        let mut older = vec![
            Ask::Service,
            Ask::Addons,
            Ask::MachineConfig,
            Ask::ToolTable,
        ];
        assert_eq!(
            service_event(&unknown, &mut older),
            Some(WatchEvent::ServiceUnsupported)
        );
        assert_eq!(
            service_event(&unknown, &mut older),
            Some(WatchEvent::AddonsUnsupported)
        );
        assert_eq!(
            service_event(&unknown, &mut older),
            Some(WatchEvent::MachineConfigUnsupported),
            "S1b-C7: a connector with tasks and add-ons but no config"
        );
        assert_eq!(
            service_event(&unknown, &mut older),
            Some(WatchEvent::ToolTableUnsupported),
            "cac8 C21: a connector with a config but no tool table"
        );
        let other = Message::Error {
            code: ErrorCode::OwnerRequired,
            message: "no".into(),
        };
        assert_eq!(service_event(&other, &mut older), None);
    }

    #[test]
    fn s1b_c3_the_machine_config_is_an_event_and_answers_its_own_ask() {
        let config = Message::MachineConfig {
            config: None,
            base: None,
        };
        let mut asks = vec![Ask::MachineConfig];
        assert_eq!(
            service_event(&config, &mut asks),
            Some(WatchEvent::MachineConfig(config.clone()))
        );
        assert!(asks.is_empty());
        let unknown = Message::Error {
            code: ErrorCode::UnknownType,
            message: "no".into(),
        };
        let mut only_config = vec![Ask::MachineConfig];
        assert_eq!(
            service_event(&unknown, &mut only_config),
            Some(WatchEvent::MachineConfigUnsupported)
        );
    }

    #[test]
    fn cac8_the_tool_table_is_an_event_and_answers_its_own_ask() {
        let table = Message::ToolTable {
            table: None,
            base: None,
        };
        let mut asks = vec![Ask::MachineConfig, Ask::ToolTable];
        assert_eq!(
            service_event(&table, &mut asks),
            Some(WatchEvent::ToolTable(table.clone()))
        );
        assert_eq!(asks, [Ask::MachineConfig]);
    }

    /// C21: a connector that answers the table's ask with `UnknownType` is one that predates it;
    /// the answer belongs to the ask in order, so earlier asks it did know stay untouched.
    #[test]
    fn cac8_an_older_connector_has_no_tool_table() {
        let unknown = Message::Error {
            code: ErrorCode::UnknownType,
            message: String::new(),
        };
        let mut asks = vec![Ask::ToolTable];
        assert_eq!(
            service_event(&unknown, &mut asks),
            Some(WatchEvent::ToolTableUnsupported)
        );
        assert!(asks.is_empty());
    }
}
