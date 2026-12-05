//! A private D-Bus session bus and a fake Avahi on it (`specs/0173` adrs, ADR 0112 decision 7):
//! a real `dbus-daemon` gives real name ownership, `NameOwnerChanged` and activation rules; the
//! fake records every call the connector makes. A missing `dbus-daemon` fails loudly.
#![cfg(all(feature = "mdns", target_os = "linux"))]
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::unused_self,
    clippy::needless_pass_by_value,
    clippy::used_underscore_binding
)]

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use zbus::OwnedObjectPath;

pub const AVAHI: &str = "org.freedesktop.Avahi";

/// `dbus-daemon` on a socket in a temporary directory, with an activation entry for Avahi that
/// would touch `activated` if anything asked the bus to start it.
pub struct PrivateBus {
    child: Child,
    pub address: String,
    pub activated: PathBuf,
    _dir: tempfile::TempDir,
}

impl PrivateBus {
    pub fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let services = root.join("services");
        std::fs::create_dir_all(&services).unwrap();
        let activated = root.join("activated");
        std::fs::write(
            services.join("avahi.service"),
            format!(
                "[D-BUS Service]\nName={AVAHI}\nExec=/bin/sh -c \"touch {}\"\n",
                activated.display()
            ),
        )
        .unwrap();
        let config = root.join("bus.conf");
        std::fs::write(
            &config,
            format!(
                "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
                 \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
                 <busconfig><type>session</type><listen>unix:path={}/bus</listen>\
                 <auth>EXTERNAL</auth><servicedir>{}</servicedir>\
                 <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\
                 <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
                root.display(),
                services.display()
            ),
        )
        .unwrap();
        let mut child = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon must be installed (package dbus) for the advertiser tests");
        let mut address = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        Self {
            child,
            address: address.trim().to_owned(),
            activated,
            _dir: dir,
        }
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Lets the executor run once, then continues.
struct YieldNow(bool);

impl std::future::Future for YieldNow {
    type Output = ();

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        if self.0 {
            std::task::Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            std::task::Poll::Pending
        }
    }
}

/// What the fake saw, in order.
pub type Calls = Arc<Mutex<Vec<String>>>;

/// What the fake's `ResolveService` answers for one instance label.
#[derive(Clone)]
pub struct FakeService {
    pub address: String,
    pub port: u16,
    pub txt: Vec<String>,
    /// The `AVAHI_LOOKUP_RESULT_LOCAL` flag: the service runs on the browsing computer.
    pub local: bool,
}

type Services = Arc<Mutex<HashMap<String, FakeService>>>;
/// The unique bus name of the client that opened a browser: the signals go to it, as Avahi's do.
type Client = Arc<Mutex<Option<String>>>;
const BROWSER_PATH: &str = "/Client1/ServiceBrowser1";

struct FakeServer {
    calls: Calls,
    group_state: Arc<AtomicI32>,
    services: Services,
    client: Client,
}

#[zbus::interface(name = "org.freedesktop.Avahi.Server")]
impl FakeServer {
    fn get_state(&self) -> i32 {
        2
    }

    async fn entry_group_new(
        &self,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        self.calls.lock().unwrap().push("EntryGroupNew".to_owned());
        let path = "/Client1/EntryGroup1";
        let group = FakeGroup {
            calls: Arc::clone(&self.calls),
            state: Arc::clone(&self.group_state),
        };
        let _ = server.at(path, group).await?;
        Ok(OwnedObjectPath::try_from(path).unwrap())
    }

    #[allow(clippy::too_many_arguments)]
    async fn service_browser_new(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(object_server)] server: &zbus::ObjectServer,
        interface: i32,
        protocol: i32,
        kind: &str,
        domain: &str,
        flags: u32,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        self.calls.lock().unwrap().push(format!(
            "ServiceBrowserNew {interface} {protocol} {kind} {domain:?} {flags}"
        ));
        *self.client.lock().unwrap() = header.sender().map(ToString::to_string);
        let browser = FakeBrowser {
            calls: Arc::clone(&self.calls),
        };
        let _ = server.at(BROWSER_PATH, browser).await?;
        Ok(OwnedObjectPath::try_from(BROWSER_PATH).unwrap())
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn resolve_service(
        &self,
        interface: i32,
        protocol: i32,
        name: &str,
        kind: &str,
        domain: &str,
        _aprotocol: i32,
        _flags: u32,
    ) -> zbus::fdo::Result<(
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
    )> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("ResolveService {name}"));
        let service = self
            .services
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .ok_or_else(|| zbus::fdo::Error::Failed(format!("no service {name}")))?;
        let txt = service.txt.iter().map(|t| t.as_bytes().to_vec()).collect();
        Ok((
            interface,
            protocol,
            name.to_owned(),
            kind.to_owned(),
            domain.to_owned(),
            "host.local".to_owned(),
            protocol,
            service.address,
            service.port,
            txt,
            if service.local { 8 } else { 4 },
        ))
    }

    fn get_alternative_service_name(&self, name: &str) -> String {
        self.calls
            .lock()
            .unwrap()
            .push(format!("GetAlternativeServiceName {name}"));
        format!("{name} #2")
    }
}

struct FakeBrowser {
    calls: Calls,
}

#[zbus::interface(name = "org.freedesktop.Avahi.ServiceBrowser")]
impl FakeBrowser {
    fn free(&self) {
        self.calls.lock().unwrap().push("BrowserFree".to_owned());
    }
}

struct FakeGroup {
    calls: Calls,
    state: Arc<AtomicI32>,
}

#[zbus::interface(name = "org.freedesktop.Avahi.EntryGroup")]
impl FakeGroup {
    #[allow(clippy::too_many_arguments)]
    fn add_service(
        &self,
        _interface: i32,
        _protocol: i32,
        _flags: u32,
        name: &str,
        kind: &str,
        _domain: &str,
        _host: &str,
        port: u16,
        txt: Vec<Vec<u8>>,
    ) {
        let txt: Vec<String> = txt
            .iter()
            .map(|t| String::from_utf8_lossy(t).into_owned())
            .collect();
        self.calls
            .lock()
            .unwrap()
            .push(format!("AddService {name}|{kind}|{port}|{}", txt.join(",")));
    }

    fn commit(&self) {
        self.state.store(2, Ordering::Relaxed);
        self.calls.lock().unwrap().push("Commit".to_owned());
    }

    fn reset(&self) {
        self.state.store(0, Ordering::Relaxed);
        self.calls.lock().unwrap().push("Reset".to_owned());
    }

    fn free(&self) {
        self.calls.lock().unwrap().push("Free".to_owned());
    }

    fn get_state(&self) -> i32 {
        self.state.load(Ordering::Relaxed)
    }
}

/// An Avahi on the bus: records calls, can raise a name collision, drop its name or its
/// connection.
pub struct FakeAvahi {
    services: Services,
    signals: Sender<(String, Vec<String>)>,
    pub calls: Calls,
    pub group_state: Arc<AtomicI32>,
    die: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl FakeAvahi {
    pub fn start(bus: &PrivateBus) -> Self {
        let calls: Calls = Arc::default();
        let services: Services = Arc::default();
        let client: Client = Arc::default();
        let (signals, signals_rx): (Sender<(String, Vec<String>)>, Receiver<_>) =
            std::sync::mpsc::channel();
        let (sv, cl) = (Arc::clone(&services), Arc::clone(&client));
        let group_state = Arc::new(AtomicI32::new(0));
        let (die, stop) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let (c, g, d, s) = (
            Arc::clone(&calls),
            Arc::clone(&group_state),
            Arc::clone(&die),
            Arc::clone(&stop),
        );
        let address = bus.address.clone();
        let (ready, ready_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            zbus::block_on(async move {
                let connection = zbus::connection::Builder::address(address.as_str())
                    .name(AVAHI)
                    .serve_at(
                        "/",
                        FakeServer {
                            calls: c,
                            group_state: g,
                            services: sv,
                            client: cl,
                        },
                    )
                    .build()
                    .await
                    .unwrap();
                ready.send(()).unwrap();
                // The connection serves only while this thread is inside `block_on`, so the wait
                // yields to it between short sleeps.
                while !d.load(Ordering::Relaxed) && !s.load(Ordering::Relaxed) {
                    YieldNow(false).await;
                    while let Ok((member, args)) = signals_rx.try_recv() {
                        let to = client.lock().unwrap().clone();
                        let iface = "org.freedesktop.Avahi.ServiceBrowser";
                        if member == "AllForNow" {
                            connection
                                .emit_signal(to.as_deref(), BROWSER_PATH, iface, "AllForNow", &())
                                .await
                                .unwrap();
                        } else {
                            let body = (
                                2_i32,
                                args[1].parse::<i32>().unwrap(),
                                args[0].as_str(),
                                "_curvyo-conn._tcp",
                                "local",
                                0_u32,
                            );
                            connection
                                .emit_signal(
                                    to.as_deref(),
                                    BROWSER_PATH,
                                    iface,
                                    member.as_str(),
                                    &body,
                                )
                                .await
                                .unwrap();
                        }
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                drop(connection);
            });
        });
        ready_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        Self {
            services,
            signals,
            calls,
            group_state,
            die,
            stop,
            thread: Some(thread),
        }
    }

    /// Teaches `ResolveService` an instance.
    pub fn serve(&self, label: &str, address: &str, port: u16, txt: &[&str], local: bool) {
        self.services.lock().unwrap().insert(
            label.to_owned(),
            FakeService {
                address: address.to_owned(),
                port,
                txt: txt.iter().map(|t| (*t).to_owned()).collect(),
                local,
            },
        );
    }

    /// The browser's `ItemNew` for `label` seen over IPv4 (protocol 0) or IPv6 (1).
    pub fn item_new(&self, label: &str, protocol: i32) {
        self.signals
            .send((
                "ItemNew".to_owned(),
                vec![label.to_owned(), protocol.to_string()],
            ))
            .unwrap();
    }

    pub fn item_remove(&self, label: &str, protocol: i32) {
        self.signals
            .send((
                "ItemRemove".to_owned(),
                vec![label.to_owned(), protocol.to_string()],
            ))
            .unwrap();
    }

    pub fn all_for_now(&self) {
        self.signals.send(("AllForNow".to_owned(), vec![])).unwrap();
    }

    /// Avahi goes away: its connection closes.
    pub fn die(&self) {
        self.die.store(true, Ordering::Relaxed);
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    /// Waits until a call equal to or starting with `prefix` was made; the calls so far.
    pub fn wait_for(&self, prefix: &str) -> Vec<String> {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            let calls = self.calls();
            if calls.iter().any(|c| c.starts_with(prefix)) {
                return calls;
            }
            assert!(Instant::now() < until, "no {prefix} in {calls:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for FakeAvahi {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
