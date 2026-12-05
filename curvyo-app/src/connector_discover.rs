//! The commands behind the Find connectors list: a search for connectors on the local network
//! that runs only between its start and its stop (`specs/0173` slice 3, Frage 537 A). The
//! webview reads the list; nothing is paired, stored or sent.

use std::sync::Mutex;
use std::time::Duration;

use curvyo_connector_io::avahi::{Browser, Bus, Snapshot};
use tauri::State;

/// How long "searching" shows when Avahi never sends `AllForNow` (adrs NS6).
const SEARCHING_LIMIT: Duration = Duration::from_secs(3);

/// The one search of the app, `None` while the list is closed.
#[derive(Default)]
pub(crate) struct Discovery(Mutex<Option<Browser>>);

impl Discovery {
    fn replace(&self, next: Option<Browser>) {
        let old = {
            let mut slot = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::replace(&mut *slot, next)
        };
        if let Some(old) = old {
            old.stop();
        }
    }
}

/// The list opened: starts the search, and ends one that is still going.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_discover_start(discovery: State<'_, Discovery>) {
    discovery.replace(Some(Browser::start(Bus::System, SEARCHING_LIMIT)));
}

/// What the search has found; a search that is not running has found nothing.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_discover_read(discovery: State<'_, Discovery>) -> Snapshot {
    let slot = discovery
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    slot.as_ref().map_or(
        Snapshot {
            available: true,
            reason: None,
            searching: false,
            entries: Vec::new(),
        },
        Browser::snapshot,
    )
}

/// The list closed: ends the search.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_discover_stop(discovery: State<'_, Discovery>) {
    discovery.replace(None);
}
