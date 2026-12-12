//! The connector's accept loop: one session thread per connection, up to the server's limit.

use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::hub::Hub;
use crate::server::MAX_CONNECTIONS;
use crate::session;

/// One open connection; dropping it frees its place.
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The listener's thread: one thread per accepted connection, at most
/// [`MAX_CONNECTIONS`] at once, until `shutdown`.
pub(crate) fn spawn_acceptor(
    listener: TcpListener,
    tls: Arc<rustls::ServerConfig>,
    hub: Arc<Hub>,
    shutdown: Arc<AtomicBool>,
) -> JoinHandle<()> {
    let open = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        while !shutdown.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, peer)) => {
                    if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS
                        || stream.set_nonblocking(false).is_err()
                    {
                        open.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                    let (tls, hub, shutdown) =
                        (Arc::clone(&tls), Arc::clone(&hub), Arc::clone(&shutdown));
                    let slot = Slot(Arc::clone(&open));
                    std::thread::spawn(move || {
                        let _slot = slot;
                        session::serve(stream, peer.ip(), &tls, hub, &shutdown);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    })
}
