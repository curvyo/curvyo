//! The USB link of a GP-GL cutter (`specs/0159` criterion 93, adrs PL31): one thread finds the
//! cutter, claims its interface (detaching the kernel's printer driver on Linux), writes and
//! reads its bulk endpoints and hands the bytes to the hub. The only module that touches USB.

use std::io::{ErrorKind, Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nusb::descriptors::TransferType;
use nusb::io::{EndpointRead, EndpointWrite};
use nusb::transfer::{Bulk, Direction, In, Out};
use nusb::{DeviceInfo, MaybeFuture as _};

use curvyo_connector_core::DeviceKey;

use crate::claims::Claim;
use crate::hub::{Hub, UsbSettings, guarded};

/// How long a read waits for bytes: how often the thread turns.
const READ_TIMEOUT: Duration = Duration::from_millis(10);

/// The Silhouette and Graphtec cutters looked for without a configured `device`, from the
/// sources of criterion 70 (`plan.md`, slice 9): Graphtec's vendor id and the product ids of
/// the Cameo 1 to 5, Portrait 1 to 4 and the CC200-20 and CC300-20.
pub const KNOWN: &[(u16, u16)] = &[
    (0x0b4d, 0x110a),
    (0x0b4d, 0x111a),
    (0x0b4d, 0x1121),
    (0x0b4d, 0x1123),
    (0x0b4d, 0x112b),
    (0x0b4d, 0x112f),
    (0x0b4d, 0x1132),
    (0x0b4d, 0x1137),
    (0x0b4d, 0x1138),
    (0x0b4d, 0x1139),
    (0x0b4d, 0x113a),
    (0x0b4d, 0x113f),
    (0x0b4d, 0x1140),
    (0x0b4d, 0x1141),
    (0x0b4d, 0x1146),
];

/// The start line of a cutter found but not claimed on Windows (finding 5).
pub const WINUSB_NOTE: &str =
    "On Windows the cutter needs the WinUSB driver (for example installed with Zadig).";

/// Whether `ids` is the configured device, or one of [`KNOWN`] when none is configured.
#[must_use]
pub fn wanted(settings: &UsbSettings, ids: (u16, u16)) -> bool {
    match settings
        .device
        .as_deref()
        .and_then(curvyo_connector_core::usb_ids)
    {
        Some(device) => device == ids,
        None => KNOWN.contains(&ids),
    }
}

struct Open {
    name: String,
    _claim: Claim,
    reader: EndpointRead<Bulk>,
    writer: EndpointWrite<Bulk>,
}

/// Finds, opens and claims the cutter; `Ok(None)` when none is attached.
fn open(hub: &Hub, settings: &UsbSettings) -> Result<Option<Open>, String> {
    let found: Option<DeviceInfo> = nusb::list_devices()
        .wait()
        .map_err(|e| e.to_string())?
        .find(|d| wanted(settings, (d.vendor_id(), d.product_id())));
    let Some(info) = found else {
        return Ok(None);
    };
    let name = format!("{:04x}:{:04x}", info.vendor_id(), info.product_id());
    let taken = hub
        .claim(DeviceKey::Usb(Some(name.clone())))
        .map_err(|by| format!("Used by {by}"))?;
    let claim = |e: nusb::Error| {
        let note = if cfg!(windows) { WINUSB_NOTE } else { "" };
        format!("Cannot claim the cutter {name}: {e}. {note}")
            .trim_end()
            .to_owned()
    };
    let device = info.open().wait().map_err(claim)?;
    let config = device.active_configuration().map_err(|e| e.to_string())?;
    let mut endpoints = None;
    for interface in config.interfaces() {
        for alt in interface.alt_settings() {
            let bulk = |direction| {
                alt.endpoints()
                    .find(|e| e.transfer_type() == TransferType::Bulk && e.direction() == direction)
                    .map(|e| e.address())
            };
            if let (Some(out), Some(input)) = (bulk(Direction::Out), bulk(Direction::In)) {
                endpoints.get_or_insert((interface.interface_number(), out, input));
            }
        }
    }
    let (number, out, input) =
        endpoints.ok_or_else(|| format!("The cutter {name} has no bulk endpoints"))?;
    let interface = device
        .detach_and_claim_interface(number)
        .wait()
        .map_err(claim)?;
    let writer = interface
        .endpoint::<Bulk, Out>(out)
        .map_err(|e| e.to_string())?
        .writer(64);
    let reader = interface
        .endpoint::<Bulk, In>(input)
        .map_err(|e| e.to_string())?
        .reader(64)
        .with_read_timeout(READ_TIMEOUT);
    Ok(Some(Open {
        name,
        _claim: taken,
        reader,
        writer,
    }))
}

struct Link {
    settings: UsbSettings,
    hub: Arc<Hub>,
    open: Option<Open>,
    next_try: Instant,
    last_problem: Option<String>,
}

impl Link {
    fn try_open(&mut self, now: Instant) {
        if now < self.next_try {
            std::thread::sleep(READ_TIMEOUT.min(self.next_try - now));
            return;
        }
        if !self.hub.may_open(now) {
            std::thread::sleep(READ_TIMEOUT);
            return;
        }
        self.next_try = now + self.settings.timing.retry;
        let link = self.settings.link_name();
        match open(&self.hub, &self.settings) {
            Ok(Some(open)) => {
                self.last_problem = None;
                self.hub.attach_usb(&self.settings, &open.name);
                self.open = Some(open);
            }
            Ok(None) => {
                self.hub
                    .open_failed(&link, "No cutter found on USB".to_owned(), now);
            }
            Err(problem) => {
                self.hub.open_failed(&link, problem.clone(), now);
                if self.last_problem.as_ref() != Some(&problem) {
                    self.hub.notice(problem.clone());
                    self.last_problem = Some(problem);
                }
            }
        }
    }

    fn fail(&mut self, error: &std::io::Error, now: Instant) {
        self.hub.lose(
            &self.settings.link_name(),
            format!("Lost the cutter: {error}"),
            now,
        );
        self.open = None;
        self.next_try = now + self.settings.timing.retry;
    }

    fn turn(&mut self, buf: &mut [u8]) {
        let Some(open) = self.open.as_mut() else {
            self.try_open(Instant::now());
            return;
        };
        let read = match open.reader.read(buf) {
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted) => 0,
            Err(e) => return self.fail(&e, Instant::now()),
        };
        let now = Instant::now();
        let exchange = self.hub.exchange(&buf[..read], now);
        if !exchange.write.is_empty()
            && let Err(e) = open
                .writer
                .write_all(&exchange.write)
                .and_then(|()| open.writer.flush())
        {
            return self.fail(&e, now);
        }
        if exchange.close {
            self.open = None;
            self.next_try = now + self.settings.timing.retry;
        }
    }
}

/// Starts the thread that owns the cutter of `settings` until `shutdown` is set.
#[must_use]
pub fn spawn(settings: UsbSettings, hub: Arc<Hub>, shutdown: Arc<AtomicBool>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut link = Link {
            settings,
            hub,
            open: None,
            next_try: Instant::now(),
            last_problem: None,
        };
        let mut buf = [0_u8; 256];
        while !shutdown.load(Ordering::Relaxed) {
            if guarded(|| link.turn(&mut buf)).is_none() {
                let now = Instant::now();
                // A cutter takes no stop that needs no answer: the port closes.
                link.hub.thread_failed(now);
                link.open = None;
                link.next_try = now + link.settings.timing.retry;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grbl::Timing;

    #[test]
    fn a_configured_device_is_the_only_one_wanted_else_the_known_ones() {
        let any = UsbSettings {
            device: None,
            timing: Timing::default(),
        };
        assert!(wanted(&any, (0x0b4d, 0x1137)));
        assert!(!wanted(&any, (0x0403, 0x6010)));
        let one = UsbSettings {
            device: Some("0403:6010".to_owned()),
            timing: Timing::default(),
        };
        assert!(wanted(&one, (0x0403, 0x6010)));
        assert!(!wanted(&one, (0x0b4d, 0x1137)));
    }
}
