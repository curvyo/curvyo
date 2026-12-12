//! The browser thread: browses one service type through Avahi while the search is open and
//! reports every sighting to its caller as an [`Event`] (`specs/0173` slice 3, ADR 0112
//! decision 5).
//!
//! Avahi sends a browser's signals to the client that asked, so a message stream made before
//! the call sees all of them. Every call carries `NoAutoStart`: a stopped `avahi-daemon` is
//! never started for a search, it reads as "Avahi is not running".

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use zbus::export::futures_core::Stream;
use zbus::message::Type;
use zbus::{MessageStream, OwnedObjectPath};

use super::BrowseError;
use super::bus::{ANY, AVAHI, Bus, SERVER, call, connect};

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

/// One resolved sighting: the address and port Avahi gives, the TXT strings, and whether it is
/// this computer's own service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The IP address as Avahi writes it.
    pub ip: String,
    /// The port.
    pub port: u16,
    /// The TXT records as byte strings `key=value`.
    pub txt: Vec<Vec<u8>>,
    /// True when the service runs on this computer.
    pub local: bool,
}

/// What the browser reports to its caller, in the order Avahi sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// An instance was seen on this interface and protocol and resolved to `record`.
    Found {
        /// The instance label.
        label: String,
        /// Avahi's protocol: 0 IPv4, 1 IPv6.
        protocol: i32,
        /// Avahi's interface index.
        interface: i32,
        /// The resolved address, port and TXT records.
        record: Record,
    },
    /// An instance went away on this interface and protocol.
    Removed {
        /// The instance label.
        label: String,
        /// Avahi's protocol: 0 IPv4, 1 IPv6.
        protocol: i32,
        /// Avahi's interface index.
        interface: i32,
    },
    /// Avahi has sent `AllForNow`: the first answers are all there is for now.
    AllForNow,
    /// The searching limit passed before `AllForNow` came; reported once.
    LimitReached,
    /// The search cannot go on; no event follows.
    Failed(BrowseError),
}

/// A running search.
#[derive(Debug)]
pub struct Browser {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Browser {
    /// Starts the search for `service_type`. `on_event` gets every event on the browser's own
    /// thread; `searching_limit` makes [`Event::LimitReached`] come when `AllForNow` does not.
    #[must_use]
    pub fn start(
        bus: Bus,
        service_type: String,
        searching_limit: Duration,
        mut on_event: impl FnMut(Event) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            let outcome = zbus::block_on(run(
                &bus,
                &service_type,
                searching_limit,
                &flag,
                &mut on_event,
            ));
            if let Err(reason) = outcome {
                on_event(Event::Failed(reason));
            }
        });
        Self { stop, thread }
    }

    /// Ends the search and the thread.
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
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
    service_type: &str,
    interface: i32,
    protocol: i32,
    label: &str,
    domain: &str,
) -> Option<Record> {
    let reply: Resolved = call(
        server,
        "ResolveService",
        &(
            interface,
            protocol,
            label,
            service_type,
            domain,
            protocol,
            0_u32,
        ),
    )
    .await
    .ok()?;
    let (_, _, _, _, _, _, _, ip, port, txt, flags) = reply;
    Some(Record {
        ip,
        port,
        txt,
        local: flags & LOCAL_FLAGS != 0,
    })
}

async fn run(
    bus: &Bus,
    service_type: &str,
    limit: Duration,
    stop: &AtomicBool,
    sink: &mut impl FnMut(Event),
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
        &(ANY, ANY, service_type, "", 0_u32),
    )
    .await
    .map_err(|_| BrowseError::SearchFailed)?;
    let started = Instant::now();
    let mut limit_passed = false;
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
        if !limit_passed && started.elapsed() >= limit {
            limit_passed = true;
            sink(Event::LimitReached);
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
                            if let Some(record) =
                                resolve(&server, service_type, interface, protocol, &label, &domain)
                                    .await
                            {
                                sink(Event::Found {
                                    label,
                                    protocol,
                                    interface,
                                    record,
                                });
                            }
                        } else {
                            sink(Event::Removed {
                                label,
                                protocol,
                                interface,
                            });
                        }
                    }
                    "AllForNow" => sink(Event::AllForNow),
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
