//! Carries each change of the hub's state to the work outside the hub: the controller's thread,
//! the setup window's close, the DNS-SD record.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread::JoinHandle;
use std::time::Instant;

use crate::announce::Announcer;
use crate::controller_link::Endpoint;
use crate::controllers::controller_for;
use crate::grbl::Timing;
use crate::hub::{ControllerChoice, Hub, TICK};

/// Why a `gpgl-usb` controller does not start in a build without the `usb` feature (criterion 93).
#[cfg_attr(feature = "usb", allow(dead_code))]
pub const NO_USB: &str = "This connector was built without USB support.";

/// One controller thread and its own stop flag.
struct Running {
    thread: JoinHandle<()>,
    stop: Arc<AtomicBool>,
}

impl Running {
    fn end(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

fn spawn_streamer(hub: Arc<Hub>, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(TICK);
            hub.tick(Instant::now());
        }
    })
}

/// The thread for `choice`; none for no controller.
fn start(hub: &Arc<Hub>, choice: &ControllerChoice) -> Option<Running> {
    let stop = Arc::new(AtomicBool::new(false));
    let thread = match choice {
        ControllerChoice::None => return None,
        ControllerChoice::Fake(_) => spawn_streamer(Arc::clone(hub), Arc::clone(&stop)),
        #[cfg(feature = "serial")]
        ControllerChoice::Serial(serial) => crate::controller_link::spawn(
            Endpoint::Serial(serial.clone()),
            Arc::clone(hub),
            Arc::clone(&stop),
        ),
        #[cfg(not(feature = "serial"))]
        ControllerChoice::Serial(serial) => {
            let detail = "This build has no serial ports".to_owned();
            hub.open_failed(&serial.port, detail, Instant::now());
            return None;
        }
        ControllerChoice::Tcp(tcp) => crate::controller_link::spawn(
            Endpoint::Tcp(tcp.clone()),
            Arc::clone(hub),
            Arc::clone(&stop),
        ),
        ControllerChoice::Linuxcnc(l) => crate::controller_link::spawn(
            Endpoint::Linuxcnc(l.clone()),
            Arc::clone(hub),
            Arc::clone(&stop),
        ),
        ControllerChoice::Smoothie(s) => crate::controller_link::spawn(
            Endpoint::Smoothie(s.clone()),
            Arc::clone(hub),
            Arc::clone(&stop),
        ),
        ControllerChoice::Duet(d) => crate::controller_link::spawn(
            Endpoint::Duet(d.clone()),
            Arc::clone(hub),
            Arc::clone(&stop),
        ),
        #[cfg(feature = "usb")]
        ControllerChoice::Usb(usb) => {
            crate::usb_link::spawn(usb.clone(), Arc::clone(hub), Arc::clone(&stop))
        }
        #[cfg(not(feature = "usb"))]
        ControllerChoice::Usb(usb) => {
            hub.open_failed(&usb.link_name(), NO_USB.to_owned(), Instant::now());
            hub.notice(NO_USB.to_owned());
            return None;
        }
    };
    Some(Running { thread, stop })
}

/// Starts the supervisor with the controller `initial`; on a new configuration it stops and joins
/// the old controller thread before it starts the new (addendum D14), so a port is never open
/// twice. It ends with `shutdown`, the controller's thread first. `closes_at` is the window's end
/// as the terminal prints it.
#[must_use]
pub fn spawn(
    hub: Arc<Hub>,
    initial: ControllerChoice,
    timing: Timing,
    closes_at: String,
    announcer: Arc<Announcer>,
    shutdown: Arc<AtomicBool>,
) -> JoinHandle<()> {
    let (requests, received) = channel();
    hub.set_supervisor(requests);
    std::thread::spawn(move || {
        let mut current = start(&hub, &initial);
        while !shutdown.load(Ordering::Relaxed) {
            match received.recv_timeout(TICK) {
                Ok(config) => {
                    if let Some(old) = current.take() {
                        old.end();
                    }
                    // The hub installed the new controller already; only its thread changes.
                    current = start(&hub, &controller_for(&config, timing));
                    announcer.sync(&hub, Instant::now());
                }
                Err(RecvTimeoutError::Timeout) => {
                    let now = Instant::now();
                    hub.check_window(now, &closes_at);
                    announcer.sync(&hub, now);
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        if let Some(old) = current.take() {
            old.end();
        }
    })
}
