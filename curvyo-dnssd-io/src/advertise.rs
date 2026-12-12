//! The advertiser thread: registers one service with Avahi and keeps it until it is stopped,
//! Avahi goes away or the registration fails (ADR 0112 decision 4).
//!
//! The thread asks Avahi for the state of its server and group every [`POLL`] instead of
//! following their `StateChanged` signals: the same rules (collision, a server that leaves
//! `RUNNING`) in a loop that needs no stream combinator, and the stop flag is read as often.
//! Every call carries `NoAutoStart`, so a stopped `avahi-daemon` is never started.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use zbus::Connection;
use zbus::OwnedObjectPath;

use super::bus::{ANY, AVAHI, Bus, SERVER, call, connect, why};

const GROUP: &str = "org.freedesktop.Avahi.EntryGroup";
/// How often the thread looks at the stop flag and at Avahi's state.
const POLL: Duration = Duration::from_millis(250);

/// `AvahiServerState`: `RUNNING`.
const SERVER_RUNNING: i32 = 2;
/// `AvahiEntryGroupState`: `COLLISION` and `FAILURE`.
const GROUP_COLLISION: i32 = 3;
const GROUP_FAILURE: i32 = 4;

/// What the advertiser registers: the service type, the instance label, the port and the TXT
/// records as `key=value` byte strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    /// The service type, such as `_example._tcp`.
    pub service_type: String,
    /// The instance label; Avahi renames it on a name collision.
    pub label: String,
    /// The port the service is reached at.
    pub port: u16,
    /// The TXT records as the byte strings a DNS-SD registration takes.
    pub txt: Vec<Vec<u8>>,
}

/// A running advertiser thread.
#[derive(Debug)]
pub struct Advertiser {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Advertiser {
    /// Starts the thread. `report` gets the reason once when the service cannot be announced or
    /// stops being announced (never more than once).
    #[must_use]
    pub fn start(
        announcement: Announcement,
        bus: Bus,
        report: impl Fn(&str) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            let outcome = zbus::block_on(run(&announcement, &bus, &flag));
            if let Err(reason) = outcome {
                report(&reason);
            }
        });
        Self { stop, thread }
    }

    /// Frees the registration and ends the thread.
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

async fn group_path(server: &zbus::Proxy<'_>) -> Result<OwnedObjectPath, String> {
    call(server, "EntryGroupNew", &()).await
}

async fn add_and_commit(
    group: &zbus::Proxy<'_>,
    label: &str,
    announcement: &Announcement,
) -> Result<(), String> {
    let _: () = call(
        group,
        "AddService",
        &(
            ANY,
            ANY,
            0_u32,
            label,
            announcement.service_type.as_str(),
            "",
            "",
            announcement.port,
            announcement.txt.clone(),
        ),
    )
    .await?;
    call(group, "Commit", &()).await
}

async fn run(announcement: &Announcement, bus: &Bus, stop: &AtomicBool) -> Result<(), String> {
    let connection: Connection = connect(bus)
        .await
        .map_err(|e| format!("no D-Bus: {}", why(&e)))?;
    let dbus = zbus::fdo::DBusProxy::new(&connection)
        .await
        .map_err(|e| e.to_string())?;
    let avahi_name = zbus::names::BusName::try_from(AVAHI).map_err(|e| e.to_string())?;
    if !dbus
        .name_has_owner(avahi_name.clone())
        .await
        .map_err(|e| e.to_string())?
    {
        return Err("Avahi is not running".to_owned());
    }
    let server = zbus::Proxy::new(&connection, AVAHI, "/", SERVER)
        .await
        .map_err(|e| why(&e))?;
    let mut label = announcement.label.clone();
    let mut group = None;
    // Each pass: stop, Avahi gone, server state, group state; then wait.
    let result = loop {
        if stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        if !dbus
            .name_has_owner(avahi_name.clone())
            .await
            .map_err(|e| e.to_string())?
        {
            break Err("Avahi went away".to_owned());
        }
        let state: i32 = call(&server, "GetState", &()).await?;
        if state == SERVER_RUNNING {
            match &group {
                None => {
                    let path = group_path(&server).await?;
                    let proxy = zbus::Proxy::new(&connection, AVAHI, path, GROUP)
                        .await
                        .map_err(|e| why(&e))?;
                    add_and_commit(&proxy, &label, announcement).await?;
                    group = Some(proxy);
                }
                Some(proxy) => {
                    let state: i32 = call(proxy, "GetState", &()).await?;
                    if state == GROUP_FAILURE {
                        break Err("Avahi could not register the service".to_owned());
                    }
                    if state == GROUP_COLLISION {
                        // Another host has our name: Avahi names a free one, the TXT records stay.
                        label =
                            call(&server, "GetAlternativeServiceName", &(label.as_str(),)).await?;
                        let _: () = call(proxy, "Reset", &()).await?;
                        add_and_commit(proxy, &label, announcement).await?;
                    }
                }
            }
        } else if let Some(proxy) = group.take() {
            // The server left RUNNING: the registration is withdrawn until it is back.
            let _: () = call(&proxy, "Reset", &()).await?;
            let _: () = call(&proxy, "Free", &()).await?;
        }
        std::thread::sleep(POLL);
    };
    if let Some(proxy) = group {
        // Free before exit, so the entry is gone when the process is (criterion 14).
        let _: Result<(), String> = call(&proxy, "Free", &()).await;
    }
    result
}
