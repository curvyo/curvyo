//! The connector's accept loop: one session thread per connection, within the slot table's
//! limits (`crate::slots`, `specs/yccg-cloud` criterion 78).

use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::hub::Hub;
use crate::session;
use crate::slots::{SlotId, Slots};

/// One open connection's place; dropping it frees it.
pub(crate) struct Place {
    slots: Arc<Mutex<Slots>>,
    id: SlotId,
}

impl Place {
    /// When this connection is cut unless it authenticated by then.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .deadline(self.id)
    }

    /// The connection authenticated: whether the table holds a place for it.
    pub(crate) fn authenticate(&self, owner: bool) -> crate::slots::Admission {
        self.slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .authenticate(self.id, owner)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .release(self.id);
    }
}

/// The listener's thread: one thread per accepted connection the slot table takes, until
/// `shutdown`. A connection over a limit is closed at once, before TLS and before any byte. The
/// TLS configuration is the hub's current one, so a rotation counts from the next accept.
pub(crate) fn spawn_acceptor(
    listener: TcpListener,
    hub: Arc<Hub>,
    shutdown: Arc<AtomicBool>,
) -> JoinHandle<()> {
    let slots = Arc::new(Mutex::new(Slots::new()));
    std::thread::spawn(move || {
        while !shutdown.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, peer)) => {
                    let id = slots
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .accept(peer.ip(), Instant::now());
                    let Some(id) = id else { continue };
                    let place = Place {
                        slots: Arc::clone(&slots),
                        id,
                    };
                    if stream.set_nonblocking(false).is_err() {
                        continue;
                    }
                    let Some(tls) = hub.tls() else { continue };
                    let (hub, shutdown) = (Arc::clone(&hub), Arc::clone(&shutdown));
                    std::thread::spawn(move || {
                        session::serve_in(stream, peer.ip(), &tls, hub, &shutdown, Some(place));
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    })
}
