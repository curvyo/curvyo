//! The standing connection of a profile: what it tells the page until its last viewer is gone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use curvyo_connector_core::{ControllerInfo, MachineSummary, Message};
use curvyo_connector_io::client::ClientError;
use curvyo_connector_io::watch::{WatchEvent, watch_with};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::connector::{ConnectorState, load_record};
use crate::connector_dial::{Turn, machine_of, with_route};
use crate::connector_link::LinkError;
use crate::connector_send::{report_resolution, send_pending};
use crate::device_keys::OpenStore;

/// The pause between two tries of the watcher (`ux-notes.md` section 4).
const RETRY: Duration = Duration::from_secs(5);

/// What the watcher sends to the page.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WatchPayload {
    profile_id: String,
    #[serde(flatten)]
    event: WatchView,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum WatchView {
    Status {
        status: Message,
    },
    /// The connector's machines: the first list after connecting, then every change
    /// (`specs/0177` criterion 22).
    Machines {
        machines: Vec<MachineSummary>,
    },
    /// The controller changed (`specs/0127`: identified after a reconnect, lost).
    Controller {
        controller: Option<ControllerInfo>,
    },
    /// The connector's job list: the first one after connecting, then every change.
    JobList {
        list: Message,
    },
    /// The maintenance tasks: the first read after connecting, then every change.
    Service {
        tasks: Message,
    },
    /// The connector predates maintenance tasks.
    ServiceUnsupported,
    /// The add-ons the connector drives by hooks (`specs/qg91-machine-heads` criterion 43).
    Addons {
        addons: Message,
    },
    /// The connector predates add-ons (criterion 44).
    AddonsUnsupported,
    /// The machine config the connector holds: the first read after connecting, then every
    /// change (`specs/bkdk-canonical-machine-interface` S1b-C3).
    MachineConfig {
        config: Message,
    },
    /// The connector predates the machine config (S1b-C7).
    MachineConfigUnsupported,
    /// The machine's tool table the connector holds (`specs/cac8` slice 4 criterion 22).
    ToolTable {
        table: Message,
    },
    /// The connector predates the tool table (criterion 21).
    ToolTableUnsupported,
    Sending {
        name: String,
    },
    Lost,
    Failed {
        error: LinkError,
    },
}

pub(crate) fn emit(app: &AppHandle, profile_id: &str, event: WatchView) {
    let _ = app.emit(
        crate::CONNECTOR_EVENT,
        WatchPayload {
            profile_id: profile_id.to_owned(),
            event,
        },
    );
}

pub(crate) fn stop_watcher(state: &ConnectorState, profile_id: &str) {
    if let Some(stop) = state
        .watchers
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(profile_id)
    {
        stop.store(true, Ordering::Relaxed);
    }
}

/// Starts the standing connection of `profile_id` while the page shows it; a running one of the
/// same profile is replaced. It tries again only while a job is in flight or a send awaits its
/// answer (`0125` B5).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_watch(
    app: AppHandle,
    open: State<'_, OpenStore>,
    state: State<'_, ConnectorState>,
    profile_id: String,
    address: String,
    machine_id: Option<String>,
) {
    stop_watcher(&state, &profile_id);
    let machine = machine_of(machine_id.as_deref());
    // Without a pairing or a machine there is nothing to watch; Test says why.
    if machine.is_none() || load_record(&app, &open, &profile_id, &address).is_err() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    state
        .watchers
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(profile_id.clone(), Arc::clone(&stop));
    std::thread::spawn(move || {
        let state = app.state::<ConnectorState>();
        let open = app.state::<OpenStore>();
        // The pairing is read from the store before every try: one renewed on another connection
        // is the one that works next (criterion 80).
        let profile = (&*profile_id, &*address, None);
        let dial = || {
            with_route(&app, &open, profile, |route, gates| {
                route.open(gates, Turn::Wait, machine)
            })
            .unwrap_or(Err(ClientError::NoLongerPaired))
        };
        watch_with(
            &dial,
            RETRY,
            &stop,
            &|| send_pending(&state.pending, &profile_id),
            |event| {
                let event = match event {
                    WatchEvent::Status(status) => {
                        let view = WatchView::Status {
                            status: status.clone(),
                        };
                        emit(&app, &profile_id, view);
                        report_resolution(&app, &state.pending, &profile_id, &status);
                        return;
                    }
                    WatchEvent::JobList(list) => {
                        emit(&app, &profile_id, WatchView::JobList { list: list.clone() });
                        report_resolution(&app, &state.pending, &profile_id, &list);
                        return;
                    }
                    WatchEvent::Machines(machines) => WatchView::Machines { machines },
                    WatchEvent::Service(tasks) => WatchView::Service { tasks },
                    WatchEvent::ServiceUnsupported => WatchView::ServiceUnsupported,
                    WatchEvent::Addons(addons) => WatchView::Addons { addons },
                    WatchEvent::AddonsUnsupported => WatchView::AddonsUnsupported,
                    WatchEvent::MachineConfig(config) => WatchView::MachineConfig { config },
                    WatchEvent::MachineConfigUnsupported => WatchView::MachineConfigUnsupported,
                    WatchEvent::ToolTable(table) => WatchView::ToolTable { table },
                    WatchEvent::ToolTableUnsupported => WatchView::ToolTableUnsupported,
                    WatchEvent::Controller(controller) => WatchView::Controller { controller },
                    WatchEvent::Lost => WatchView::Lost,
                    WatchEvent::Failed(e) => WatchView::Failed { error: e.into() },
                };
                emit(&app, &profile_id, event);
            },
        );
    });
}

/// Ends the standing connection of `profile_id` (its last viewer is gone).
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_unwatch(state: State<'_, ConnectorState>, profile_id: String) {
    stop_watcher(&state, &profile_id);
}
