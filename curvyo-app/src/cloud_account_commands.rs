//! The Tauri commands of the Account block and the host's two edges (key store, window): each
//! forwards to [`CloudHost`] and returns only what that returns.

use std::sync::Arc;

use curvyo_storage_io::{CredentialStore, credential_slot};
use tauri::{AppHandle, Manager, State};

use crate::cloud_account::{CloudHost, CloudMe, Raw, SignOut};
use crate::cloud_signin::{Hooks, Progress};

/// Points the cloud sessions at this system's key store, under this installation's slot.
pub(crate) fn use_system_key_store(app: &AppHandle) {
    let Ok(dir) = app.path().app_data_dir() else {
        return;
    };
    let Ok(slot) = credential_slot(&dir) else {
        return;
    };
    app.state::<CloudHost>()
        .use_keys(Arc::new(move || CredentialStore::keychain(&slot)));
}

/// Brings the window back after a sign-in: raised where the system lets it, else its taskbar entry
/// asks for attention (informational).
fn bring_back(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
        if !window.is_focused().unwrap_or(false) {
            let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
        }
    }
}

/// The Account block's cloud: `None`, or the cloud with its `/api/me`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_me(host: State<'_, CloudHost>, address: String) -> CloudMe {
    host.me(&address)
}

/// The press on a provider's button.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_sign_in_start(
    app: AppHandle,
    host: State<'_, CloudHost>,
    address: String,
    provider: String,
) -> Progress {
    let back = app.clone();
    let hooks = Hooks {
        open: Box::new(|address| open::that_detached(address).is_ok()),
        back: Box::new(move || bring_back(&back)),
    };
    host.sign_in(&address, &provider, hooks)
}

/// What the running sign-in is at.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_sign_in_read(host: State<'_, CloudHost>) -> Progress {
    host.sign_in_progress()
}

/// Cancel.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_sign_in_cancel(host: State<'_, CloudHost>) {
    host.cancel_sign_in();
}

/// Sign out, here or everywhere.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_sign_out(
    host: State<'_, CloudHost>,
    address: String,
    everywhere: bool,
) -> SignOut {
    host.sign_out(&address, everywhere)
}

/// `GET /api/account` with the bearer.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_account(host: State<'_, CloudHost>, address: String) -> Raw {
    host.account(&address)
}

/// `POST /api/ticket` with the bearer: one ticket for one connection to this cloud's relay.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_ticket(host: State<'_, CloudHost>, address: String) -> Raw {
    host.ticket(&address)
}

/// `GET /api/sessions` with the bearer.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_sessions(host: State<'_, CloudHost>, address: String) -> Raw {
    host.sessions(&address)
}

/// `POST /api/sessions/revoke` with the bearer.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_revoke(host: State<'_, CloudHost>, address: String, id: String) -> Raw {
    host.revoke(&address, &id)
}
