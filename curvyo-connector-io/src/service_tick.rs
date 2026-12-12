//! The connector's minute timer for the maintenance tasks (`specs/zxzg-machine-maintenance`
//! MM12): a Days task becomes due with the clock, without a job or a call, so the subscribers are
//! told from here; it runs with or without a controller.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::hub::{Hub, wall_now};

/// How often the Days tasks are judged.
const PERIOD: Duration = Duration::from_secs(60);
/// How often the thread looks at the shutdown flag.
const NAP: Duration = Duration::from_millis(250);

/// Ticks `hub` once a minute with the wall clock until `shutdown`.
pub(crate) fn spawn(hub: Arc<Hub>, shutdown: Arc<AtomicBool>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut last = Instant::now();
        while !shutdown.load(Ordering::Relaxed) {
            std::thread::sleep(NAP);
            if last.elapsed() >= PERIOD {
                last = Instant::now();
                hub.service_tick(&wall_now());
            }
        }
    })
}
