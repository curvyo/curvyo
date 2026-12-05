//! The app's search for connectors: one thread that browses `_curvyo-conn._tcp` through Avahi
//! while the Find connectors list is open and keeps the list for the webview to read
//! (`specs/0173` slice 3, ADR 0112 decision 5).
//!
//! Avahi sends a browser's signals to the client that asked, so a message stream made before
//! the call sees all of them. Every call carries `NoAutoStart`: a stopped `avahi-daemon` is
//! never started for a search, it reads as "Avahi is not running".

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use curvyo_connector_core::dns_sd::{self, Discovered, Roster, Sighting};
use zbus::export::futures_core::Stream;
use zbus::message::Type;
use zbus::{MessageStream, OwnedObjectPath};

use super::advertise::{ANY, AVAHI, SERVER, call, connect};
use super::{BrowseError, Bus, Snapshot};

const BROWSER: &str = "org.freedesktop.Avahi.ServiceBrowser";
/// How often the thread looks at the stop flag and at Avahi's name.
const POLL: Duration = Duration::from_millis(100);
/// `AVAHI_LOOKUP_RESULT_LOCAL` and `AVAHI_LOOKUP_RESULT_OUR_OWN`.
const LOCAL_FLAGS: u32 = 8 | 16;

/// What `Server.ResolveService` answers: interface, protocol, name, type, domain, host, address
/// protocol, address, port, TXT, flags.
type Resolved = (
    i32,
    i32,
    String,
    String,
    String,
    String,
    i32,
    String,
    u16,
    Vec<Vec<u8>>,
    u32,
);

/// A running search.
#[derive(Debug)]
pub struct Browser {
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<Snapshot>>,
    thread: JoinHandle<()>,
}

impl Browser {
    /// Starts the search. `searching_limit` ends the "searching" state when Avahi's `AllForNow`
    /// does not come (3 s in the app).
    #[must_use]
    pub fn start(bus: Bus, searching_limit: Duration) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(Snapshot::started()));
        let (flag, shared) = (Arc::clone(&stop), Arc::clone(&state));
        let thread = std::thread::spawn(move || {
            let outcome = zbus::block_on(run(&bus, searching_limit, &flag, &shared));
            if let Err(reason) = outcome {
                set(&shared, |s| *s = Snapshot::unavailable(reason));
            }
        });
        Self {
            stop,
            state,
            thread,
        }
    }

    /// The list as it stands now.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Ends the search and the thread.
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

fn set(state: &Mutex<Snapshot>, change: impl FnOnce(&mut Snapshot)) {
    change(
        &mut state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
}

/// Lets the connection's tasks run once, then continues.
struct YieldNow(bool);

impl std::future::Future for YieldNow {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

enum Next {
    Message(zbus::Message),
    Idle,
    Closed,
}

/// The next message, waiting at most `wait`; the thread's own wait, as the advertiser has it.
async fn next(stream: &mut MessageStream, wait: Duration) -> Next {
    let until = Instant::now() + wait;
    loop {
        let mut cx = Context::from_waker(Waker::noop());
        match Pin::new(&mut *stream).poll_next(&mut cx) {
            Poll::Ready(Some(Ok(message))) => return Next::Message(message),
            Poll::Ready(Some(Err(_)) | None) => return Next::Closed,
            Poll::Pending => {}
        }
        if Instant::now() >= until {
            return Next::Idle;
        }
        YieldNow(false).await;
        std::thread::sleep(Duration::from_millis(2));
    }
}

async fn resolve(
    server: &zbus::Proxy<'_>,
    interface: i32,
    protocol: i32,
    label: &str,
    domain: &str,
) -> Option<(Discovered, Sighting)> {
    let reply: Resolved = call(
        server,
        "ResolveService",
        &(
            interface,
            protocol,
            label,
            dns_sd::SERVICE_TYPE,
            domain,
            protocol,
            0_u32,
        ),
    )
    .await
    .ok()?;
    let (_, _, _, _, _, _, _, ip, port, txt, flags) = reply;
    let local = flags & LOCAL_FLAGS != 0;
    let (name, proto) = dns_sd::read_txt(&txt);
    let address = dns_sd::address_of(&ip, port, local)?;
    Some((
        Discovered {
            name: name.unwrap_or_else(|| label.to_owned()),
            address,
            proto,
            local,
        },
        Sighting {
            protocol,
            interface,
        },
    ))
}

async fn run(
    bus: &Bus,
    limit: Duration,
    stop: &AtomicBool,
    state: &Mutex<Snapshot>,
) -> Result<(), BrowseError> {
    let connection = connect(bus).await.map_err(|_| BrowseError::NoSystemBus)?;
    let dbus = zbus::fdo::DBusProxy::new(&connection)
        .await
        .map_err(|_| BrowseError::NoSystemBus)?;
    let avahi = zbus::names::BusName::try_from(AVAHI).map_err(|_| BrowseError::SearchFailed)?;
    let owned = async { dbus.name_has_owner(avahi.clone()).await };
    if !owned.await.map_err(|_| BrowseError::SearchFailed)? {
        return Err(BrowseError::AvahiNotRunning);
    }
    let mut stream = MessageStream::from(&connection);
    let server = zbus::Proxy::new(&connection, AVAHI, "/", SERVER)
        .await
        .map_err(|_| BrowseError::SearchFailed)?;
    let path: OwnedObjectPath = call(
        &server,
        "ServiceBrowserNew",
        &(ANY, ANY, dns_sd::SERVICE_TYPE, "", 0_u32),
    )
    .await
    .map_err(|_| BrowseError::SearchFailed)?;
    let started = Instant::now();
    let mut roster = Roster::default();
    let result = loop {
        if stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        if !dbus
            .name_has_owner(avahi.clone())
            .await
            .map_err(|_| BrowseError::SearchFailed)?
        {
            break Err(BrowseError::AvahiStopped);
        }
        if started.elapsed() >= limit {
            set(state, |s| s.searching = false);
        }
        match next(&mut stream, POLL).await {
            Next::Idle => {}
            Next::Closed => break Err(BrowseError::AvahiStopped),
            Next::Message(message) => {
                if message.message_type() != Type::Signal {
                    continue;
                }
                let header = message.header();
                let (Some(interface), Some(member), Some(from)) =
                    (header.interface(), header.member(), header.path())
                else {
                    continue;
                };
                if interface.as_str() != BROWSER || from.as_str() != path.as_str() {
                    continue;
                }
                match member.as_str() {
                    "ItemNew" | "ItemRemove" => {
                        let Ok((interface, protocol, label, _, domain, _)) = message
                            .body()
                            .deserialize::<(i32, i32, String, String, String, u32)>()
                        else {
                            continue;
                        };
                        if member.as_str() == "ItemNew" {
                            if let Some((entry, sighting)) =
                                resolve(&server, interface, protocol, &label, &domain).await
                            {
                                roster.add(&label, sighting, entry);
                            }
                        } else {
                            roster.remove(
                                &label,
                                Sighting {
                                    protocol,
                                    interface,
                                },
                            );
                        }
                        set(state, |s| s.entries = roster.entries());
                    }
                    "AllForNow" => set(state, |s| s.searching = false),
                    "Failure" => break Err(BrowseError::SearchFailed),
                    _ => {}
                }
            }
        }
    };
    if result.is_ok() {
        // Best effort: Avahi frees the browser when the connection closes in any case.
        if let Ok(proxy) = zbus::Proxy::new(&connection, AVAHI, path, BROWSER).await {
            let _: Result<(), String> = call(&proxy, "Free", &()).await;
        }
    }
    result
}
